//! Native Zero-Window Virtual iOS 27 (`vphone-windows` + `REIMS_VGPU_SHM`) bridge
//! for GTA VI's real 3D in-hand smartphone.
//!
//! Zero desktop windows, zero window-capture hacks:
//! - `qemu-system-aarch64.exe` runs 100% headless (`CREATE_NO_WINDOW`, `REIMS_VGPU_SHM=1`)
//! - `reims-vgpu`'s offscreen Vulkan presenter writes 60 FPS BGRA frames directly into
//!   Windows Named Shared Memory (`Local\GTA6_VPhone_FB`)
//! - GTA VI's 3D phone maps `Local\GTA6_VPhone_FB` directly onto Jason/Lucia's phone glass
//! - GTA VI phone inputs (directional swipes, taps, pointer touches, Home gesture) write
//!   directly into `Local\GTA6_VPhone_Input` -> QEMU's virtual iPhone touchscreen!

use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::path::Path;
use std::process::Command;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::Arc;
use std::time::Duration;

static VPHONE_FREELOOK: AtomicBool = AtomicBool::new(false);

pub fn set_freelook(enabled: bool) {
    VPHONE_FREELOOK.store(enabled, Ordering::Release);
}

use crate::audio::{AudioEngine, MusicTrack, Sfx};
use crate::canvas::{Canvas, Color, Rect};
use crate::game::{GameCommand, GameInput, GameMeta, PhoneGame};
use crate::storage::SaveData;

fn vphone_runtime_dir() -> std::path::PathBuf {
    std::env::var("POCKET_IOS_RUNTIME_DIR")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|_| std::path::PathBuf::from("vphone-runtime"))
}

fn vphone_vm_dir() -> std::path::PathBuf {
    std::env::var("POCKET_IOS_VM_DIR")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|_| std::path::PathBuf::from("vphone-ios27"))
}

#[derive(Clone, Copy)]
struct ActiveSwipe {
    x0: f32,
    y0: f32,
    x1: f32,
    y1: f32,
    elapsed: f32,
    duration: f32,
}

#[derive(Clone, Copy)]
struct ActivePinch {
    cx: f32,
    cy: f32,
    r0: f32,
    r1: f32,
    elapsed: f32,
    duration: f32,
}

pub struct VphoneIosGame {
    time: f32,
    shm: shm::ShmClient,
    vm_started: bool,
    auto_launched_subway: Arc<AtomicBool>,
    is_landscape: Arc<AtomicBool>,
    landscape_deg: Arc<AtomicU32>,
    subway_thread_started: bool,
    status_line: String,
    frame_w: u32,
    frame_h: u32,
    last_seq: u32,
    frame_rgba: Vec<u8>,
    swipe: Option<ActiveSwipe>,
    pinch: Option<ActivePinch>,
    pointer_down: bool,
    cursor_pos: Option<(f32, f32)>,
    prev_keys: [bool; 64],
}

impl Default for VphoneIosGame {
    fn default() -> Self {
        Self::new()
    }
}

impl VphoneIosGame {
    pub fn new() -> Self {
        Self {
            time: 0.0,
            shm: shm::ShmClient::new(),
            vm_started: false,
            auto_launched_subway: Arc::new(AtomicBool::new(false)),
            is_landscape: Arc::new(AtomicBool::new(false)),
            landscape_deg: Arc::new(AtomicU32::new(0)),
            subway_thread_started: false,
            status_line: "BOOTING HEADLESS iOS 27 (ZERO-WINDOW)...".to_owned(),
            frame_w: 0,
            frame_h: 0,
            last_seq: 0,
            frame_rgba: Vec::new(),
            swipe: None,
            pinch: None,
            pointer_down: false,
            cursor_pos: None,
            prev_keys: [false; 64],
        }
    }

    fn ensure_headless_vm_started(&mut self) {
        if self.vm_started {
            return;
        }
        // If Local\GTA6_VPhone_FB is already live (started by launcher), just attach!
        if self.shm.try_connect() && self.shm.has_frames() {
            self.vm_started = true;
            self.start_subway_autolaunch_thread();
            return;
        }
        let vm_dir = vphone_vm_dir();
        // The launcher gives the app folder itself; an older layout gives its parent.
        let rt_dir = match vphone_runtime_dir() {
            d if d.join("bin").join("qemu-system-aarch64.exe").exists() => d,
            d => d.join("app"),
        };
        let disk = vm_dir.join("Disk.img");
        let qemu = rt_dir.join("bin").join("qemu-system-aarch64.exe");
        let ecid_path = vm_dir.join("ecid");
        if !disk.exists() || !qemu.exists() || !ecid_path.exists() {
            self.status_line = format!("MISSING VPHONE FILES ({})", vm_dir.display());
            return;
        }
        let ecid = std::fs::read_to_string(ecid_path)
            .unwrap_or_default()
            .trim()
            .to_owned();
        if ecid.is_empty() {
            return;
        }
        self.vm_started = true;
        self.status_line = "STARTING HEADLESS iOS 27 ENGINE...".to_owned();

        let vphone_ps1 = rt_dir.join("vphone.ps1");
        let mut cmd = Command::new("powershell");
        cmd.args([
            "-NoProfile",
            "-ExecutionPolicy",
            "Bypass",
            "-File",
            &vphone_ps1.to_string_lossy(),
            "-VM",
            &vm_dir.to_string_lossy(),
            "-NoBar",
        ])
        .env("REIMS_VGPU_SHM", "1");

        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            cmd.creation_flags(CREATE_NO_WINDOW);
        }

        let _ = cmd.spawn();
        self.start_subway_autolaunch_thread();
    }

    fn start_subway_autolaunch_thread(&mut self) {
        if self.subway_thread_started {
            return;
        }
        self.subway_thread_started = true;
        let done = Arc::clone(&self.auto_launched_subway);
        let is_land = Arc::clone(&self.is_landscape);
        let land_deg = Arc::clone(&self.landscape_deg);
        std::thread::Builder::new()
            .name("vphone-daemon".to_owned())
            .spawn(move || {
                // 1. Poll vphoned on 127.0.0.1:4456 until iOS 27 boots, then unlock onto Home Screen
                //    and ensure AssistiveTouch is enabled.
                for _ in 0..90 {
                    if vphoned_rpc("screen.unlock", "{}") {
                        let _ = vphoned_rpc(
                            "settings.set",
                            r#"{"domain":"com.apple.Accessibility","key":"AssistiveTouchEnabled","value":true}"#,
                        );
                        let _ = vphoned_rpc(
                            "settings.set",
                            r#"{"domain":"com.apple.Accessibility","key":"AssistiveTouchEnabledByiTunes","value":true}"#,
                        );
                        let _ = vphoned_rpc(
                            "notify.post",
                            r#"{"name":"com.apple.accessibility.assistivetouch.status"}"#,
                        );
                        done.store(true, Ordering::Release);
                        break;
                    }
                    std::thread::sleep(Duration::from_secs(2));
                }
                // 2. Continuously poll iOS orientation so GTA VI's 3D phone auto-rotates for landscape apps!
                loop {
                    if let Some(body) = vphoned_rpc_body("display.orientation", "{}") {
                        let deg = if body.contains("\"degrees\":90") || body.contains("\"degrees\": 90") {
                            90u32
                        } else if body.contains("\"degrees\":270") || body.contains("\"degrees\": 270") {
                            270u32
                        } else {
                            0u32
                        };
                        land_deg.store(deg, Ordering::Release);
                        is_land.store(deg == 90 || deg == 270, Ordering::Release);
                    }
                    std::thread::sleep(Duration::from_millis(400));
                }
            })
            .ok();
    }

    fn start_swipe(&mut self, dx: f32, dy: f32) {
        let s = ActiveSwipe {
            x0: 0.50 - dx * 0.22,
            y0: 0.56 - dy * 0.22,
            x1: 0.50 + dx * 0.24,
            y1: 0.56 + dy * 0.24,
            elapsed: 0.0,
            duration: 0.085,
        };
        self.shm.push_touch(0, s.x0, s.y0, true);
        self.swipe = Some(s);
    }

    fn tick_swipe(&mut self, dt: f32) {
        let Some(mut s) = self.swipe else {
            return;
        };
        s.elapsed += dt;
        let t = (s.elapsed / s.duration).clamp(0.0, 1.0);
        let x = s.x0 + (s.x1 - s.x0) * t;
        let y = s.y0 + (s.y1 - s.y0) * t;
        if t >= 1.0 {
            self.shm.push_touch(0, x, y, true);
            self.shm.push_touch(0, x, y, false);
            self.swipe = None;
        } else {
            self.shm.push_touch(0, x, y, true);
            self.swipe = Some(s);
        }
    }
    fn start_pinch(&mut self, zoom_in: bool) {
        let (px, py) = self.cursor_pos.unwrap_or((0.50, 0.45));
        let cx = px.clamp(0.22, 0.78);
        let cy = py.clamp(0.22, 0.78);
        let (r0, r1) = if zoom_in { (0.045, 0.175) } else { (0.175, 0.045) };
        let (x0, y0) = self.to_guest_xy(cx - r0, cy - r0);
        let (x1, y1) = self.to_guest_xy(cx + r0, cy + r0);
        self.shm.push_touch(0, x0, y0, true);
        self.shm.push_touch(1, x1, y1, true);
        self.pinch = Some(ActivePinch {
            cx,
            cy,
            r0,
            r1,
            elapsed: 0.0,
            duration: 0.16,
        });
    }

    fn tick_pinch(&mut self, dt: f32) {
        let Some(mut p) = self.pinch else {
            return;
        };
        p.elapsed += dt;
        let t = (p.elapsed / p.duration).clamp(0.0, 1.0);
        let r = p.r0 + (p.r1 - p.r0) * t;
        let (x0, y0) = self.to_guest_xy(p.cx - r, p.cy - r);
        let (x1, y1) = self.to_guest_xy(p.cx + r, p.cy + r);
        if t >= 1.0 {
            self.shm.push_touch(0, x0, y0, true);
            self.shm.push_touch(1, x1, y1, true);
            self.shm.push_touch(0, x0, y0, false);
            self.shm.push_touch(1, x1, y1, false);
            self.pinch = None;
        } else {
            self.shm.push_touch(0, x0, y0, true);
            self.shm.push_touch(1, x1, y1, true);
            self.pinch = Some(p);
        }
    }

    fn cancel_pinch(&mut self) {
        if let Some(p) = self.pinch.take() {
            let t = (p.elapsed / p.duration).clamp(0.0, 1.0);
            let r = p.r0 + (p.r1 - p.r0) * t;
            let (x0, y0) = self.to_guest_xy(p.cx - r, p.cy - r);
            let (x1, y1) = self.to_guest_xy(p.cx + r, p.cy + r);
            self.shm.push_touch(0, x0, y0, false);
            self.shm.push_touch(1, x1, y1, false);
        }
    }

    fn to_guest_xy(&self, px: f32, py: f32) -> (f32, f32) {
        let px = px.clamp(0.0, 1.0);
        let py = py.clamp(0.0, 1.0);
        match self.landscape_deg.load(Ordering::Acquire) {
            // Matches 90° CCW 3D phone glass right-side-up orientation
            90 => (py, 1.0 - px),
            270 => (1.0 - py, px),
            _ => (px, py),
        }
    }

    #[cfg(windows)]
    fn poll_typing_keys(&mut self) {
        if VPHONE_FREELOOK.load(Ordering::Acquire) {
            return;
        }
        // Windows VK -> USB HID Keyboard Page (0x07) usage IDs for native iOS typing.
        // Arrow keys, Backspace (iOS Home), Tab (Free-Look toggle), and Space (Tap/Shutter)
        // are intentionally excluded so they never conflict with phone navigation/camera!
        const KEY_MAP: &[(i32, u16)] = &[
            (0x41, 0x04), (0x42, 0x05), (0x43, 0x06), (0x44, 0x07), (0x45, 0x08), (0x46, 0x09),
            (0x47, 0x0A), (0x48, 0x0B), (0x49, 0x0C), (0x4A, 0x0D), (0x4B, 0x0E), (0x4C, 0x0F),
            (0x4D, 0x10), (0x4E, 0x11), (0x4F, 0x12), (0x50, 0x13), (0x51, 0x14), (0x52, 0x15),
            (0x53, 0x16), (0x54, 0x17), (0x55, 0x18), (0x56, 0x19), (0x57, 0x1A), (0x58, 0x1B),
            (0x59, 0x1C), (0x5A, 0x1D),
            (0x31, 0x1E), (0x32, 0x1F), (0x33, 0x20), (0x34, 0x21), (0x35, 0x22),
            (0x36, 0x23), (0x37, 0x24), (0x38, 0x25), (0x39, 0x26), (0x30, 0x27),
            (0x0D, 0x28), // Enter
            (0x08, 0x2A), // Backspace (typing in Unlocked Touch Mode)
            (0x20, 0x2C), // Space (typing in Unlocked Touch Mode)
            (0xBD, 0x2D), // - _
            (0xBB, 0x2E), // = +
            (0xDB, 0x2F), // [ {
            (0xDD, 0x30), // ] }
            (0xBA, 0x33), // ; :
            (0xDE, 0x34), // ' "
            (0xC0, 0x35), // ` ~
            (0xBC, 0x36), // , <
            (0xBE, 0x37), // . >
            (0xBF, 0x38), // / ?
            (0x2E, 0x4C), // Delete
            (0xA0, 0xE1), // LShift
            (0xA1, 0xE5), // RShift
        ];
        #[link(name = "user32")]
        unsafe extern "system" {
            fn GetAsyncKeyState(vkey: i32) -> i16;
            fn GetForegroundWindow() -> isize;
            fn GetWindowThreadProcessId(hwnd: isize, pid: *mut u32) -> u32;
        }
        let mut fg_pid = 0u32;
        unsafe { GetWindowThreadProcessId(GetForegroundWindow(), &mut fg_pid) };
        let focused = fg_pid == std::process::id();
        for (idx, &(vk, hid)) in KEY_MAP.iter().enumerate() {
            let down = focused && unsafe { GetAsyncKeyState(vk) } < 0;
            if down != self.prev_keys[idx] {
                self.prev_keys[idx] = down;
                self.shm.push_key(hid, down);
            }
        }
    }

    #[cfg(not(windows))]
    fn poll_typing_keys(&mut self) {}
}

fn vphoned_rpc_body(method: &str, params_json: &str) -> Option<String> {
    let addr: SocketAddr = "127.0.0.1:4456".parse().unwrap();
    let mut stream = TcpStream::connect_timeout(&addr, Duration::from_millis(800)).ok()?;
    let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(3)));
    stream.write_all(b"CONNECT 1339\n").ok()?;
    let mut line = [0u8; 64];
    let mut n = 0usize;
    while n < line.len() {
        let mut b = [0u8; 1];
        stream.read_exact(&mut b).ok()?;
        line[n] = b[0];
        n += 1;
        if b[0] == b'\n' {
            break;
        }
    }
    if !line[..n].starts_with(b"OK") {
        return None;
    }
    let body = format!(r#"{{"method":"{method}","params":{params_json},"id":1}}"#);
    let req = format!(
        "POST /v1/rpc HTTP/1.1\r\nHost: localhost\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
        body.len(),
        body
    );
    stream.write_all(req.as_bytes()).ok()?;
    let mut resp = [0u8; 512];
    let got = stream.read(&mut resp).unwrap_or(0);
    if got > 12 && resp[..got].starts_with(b"HTTP/1.1 200") {
        Some(String::from_utf8_lossy(&resp[..got]).into_owned())
    } else {
        None
    }
}

fn vphoned_rpc(method: &str, params_json: &str) -> bool {
    vphoned_rpc_body(method, params_json).is_some()
}

impl PhoneGame for VphoneIosGame {
    fn meta(&self) -> GameMeta {
        GameMeta {
            id: "vphone_ios27",
            title: "iOS 27 (IPHONE)",
            genre: "REAL HEADLESS iOS 27 • PERSISTENT",
            accent_top: Color::rgb(46, 152, 255),
            accent_bottom: Color::rgb(168, 72, 255),
            prefers_landscape_in_focus: false,
        }
    }

    fn is_landscape(&self) -> bool {
        self.is_landscape.load(Ordering::Acquire)
    }

    fn summary_line(&self, _save: &SaveData) -> String {
        if self.frame_w > 0 {
            "LIVE HEADLESS iOS 27 • 60 FPS SHM".to_owned()
        } else {
            "REAL iOS 27 • ALL BUNS APPS & SAVES".to_owned()
        }
    }

    fn badge_text(&self, _save: &SaveData) -> String {
        if self.frame_w > 0 {
            "LIVE".to_owned()
        } else {
            "iOS 27".to_owned()
        }
    }

    fn on_enter(&mut self, audio: &AudioEngine, _save: &SaveData) {
        audio.set_music(MusicTrack::None, false);
        self.swipe = None;
        self.cancel_pinch();
        self.pointer_down = false;
        self.ensure_headless_vm_started();
    }

    fn on_exit(&mut self, _audio: &AudioEngine) {
        self.cancel_pinch();
        if self.pointer_down {
            self.shm.push_touch(0, 0.5, 0.5, false);
        }
        self.pointer_down = false;
        self.swipe = None;
    }

    fn update(
        &mut self,
        dt: f32,
        input: &GameInput,
        audio: &AudioEngine,
        _save: &mut SaveData,
    ) -> GameCommand {
        self.time += dt;
        if input.back_pressed {
            audio.play(Sfx::UiBack);
            return GameCommand::ExitToLibrary;
        }

        if !self.shm.is_connected() {
            self.shm.try_connect();
            if input.action_pressed {
                audio.play(Sfx::UiTap);
                self.vm_started = false;
                self.ensure_headless_vm_started();
            }
        }

        if self.shm.is_connected() {
            self.poll_typing_keys();
            self.tick_swipe(dt);
            self.tick_pinch(dt);

            if let Some((px, py)) = input.pointer {
                self.cursor_pos = Some((px, py));
                let (gx, gy) = self.to_guest_xy(px, py);
                if input.pointer_down && !self.pointer_down {
                    self.swipe = None;
                    self.cancel_pinch();
                    self.shm.push_touch(0, gx, gy, true);
                    self.pointer_down = true;
                } else if input.pointer_down && self.pointer_down {
                    self.shm.push_touch(0, gx, gy, true);
                } else if !input.pointer_down && self.pointer_down {
                    self.shm.push_touch(0, gx, gy, false);
                    self.pointer_down = false;
                }
            } else if self.pointer_down {
                let (px, py) = self.cursor_pos.unwrap_or((0.5, 0.5));
                let (gx, gy) = self.to_guest_xy(px, py);
                self.shm.push_touch(0, gx, gy, false);
                self.pointer_down = false;
            }

            if !self.pointer_down && self.swipe.is_none() && self.pinch.is_none() {
                if input.wheel_delta != 0 {
                    self.start_pinch(input.wheel_delta > 0);
                } else if input.left_pressed {
                    self.start_swipe(-1.0, 0.0);
                } else if input.right_pressed {
                    self.start_swipe(1.0, 0.0);
                } else if input.up_pressed {
                    self.start_swipe(0.0, -1.0);
                } else if input.down_pressed {
                    self.start_swipe(0.0, 1.0);
                } else if input.action_pressed {
                    // Timed 55ms tap at cursor (or iOS 27 Camera shutter button in Free-Look mode!)
                    let (px, py) = self.cursor_pos.unwrap_or((0.50, 0.835));
                    let (tx, ty) = self.to_guest_xy(px, py);
                    let s = ActiveSwipe {
                        x0: tx,
                        y0: ty,
                        x1: tx,
                        y1: ty,
                        elapsed: 0.0,
                        duration: 0.055,
                    };
                    self.shm.push_touch(0, tx, ty, true);
                    self.swipe = Some(s);
                }
            }

            if input.alt_pressed {
                // Right-Click / Home key / Gamepad X: press real iOS Home button via vphoned!
                std::thread::spawn(|| {
                    let _ = vphoned_rpc("input.button", r#"{"name":"home"}"#);
                });
            }

            if let Some((w, h, seq)) =
                self.shm
                    .read_frame(self.last_seq, &mut self.frame_rgba)
            {
                self.frame_w = w;
                self.frame_h = h;
                self.last_seq = seq;
            }
        }

        GameCommand::Continue
    }

    fn draw_icon(&self, canvas: &mut Canvas, rect: Rect) {
        let r = (rect.w.min(rect.h) * 0.24).max(6.0);
        canvas.fill_rounded_gradient_v(
            rect,
            r,
            Color::rgb(46, 152, 255),
            Color::rgb(148, 72, 255),
        );
        canvas.stroke_rounded_rect(rect, r, 1.5, Color::rgba(255, 255, 255, 190));
        let cx = rect.x + rect.w * 0.5;
        let cy = rect.y + rect.h * 0.5;
        let s = (rect.w / 48.0).clamp(0.7, 2.5);
        canvas.draw_text_centered_shadow(
            "iOS",
            cx,
            cy - 10.0 * s,
            1.5 * s,
            Color::WHITE,
            Color::rgba(8, 16, 36, 200),
        );
        canvas.draw_text_centered(
            "27",
            cx,
            cy + 5.0 * s,
            1.15 * s,
            Color::rgb(220, 240, 255),
        );
    }

    fn render(&self, canvas: &mut Canvas, _save: &SaveData) {
        let cw = canvas.width as usize;
        let ch = canvas.height as usize;
        if self.frame_w > 0 && self.frame_h > 0 && !self.frame_rgba.is_empty() {
            let sw = self.frame_w as usize;
            let sh = self.frame_h as usize;
            // Clear to pure black so pillarbox edges blend seamlessly into GTA VI's 3D phone glass
            for px in canvas.pixels.chunks_exact_mut(4) {
                px[0] = 0;
                px[1] = 0;
                px[2] = 0;
                px[3] = 255;
            }
            // Aspect-preserving contain fit (rotates 90° automatically when iOS app goes landscape!)
            let deg = self.landscape_deg.load(Ordering::Acquire);
            let rot90 = cw > ch && sw < sh && (deg == 90 || deg == 270);
            let (eff_w, eff_h) = if rot90 { (sh, sw) } else { (sw, sh) };
            let scale = (cw as f32 / eff_w as f32).min(ch as f32 / eff_h as f32);
            let dw = ((eff_w as f32 * scale).round() as usize).clamp(1, cw);
            let dh = ((eff_h as f32 * scale).round() as usize).clamp(1, ch);
            let ox = (cw - dw) / 2;
            let oy = (ch - dh) / 2;
            for dy in 0..dh {
                let dst_row = (oy + dy) * cw * 4;
                for dx in 0..dw {
                    let (sx, sy) = if rot90 {
                        let u = ((dx * sh) / dw.max(1)).min(sh - 1);
                        let v = ((dy * sw) / dh.max(1)).min(sw - 1);
                        if deg == 90 {
                            (v, (sh - 1).saturating_sub(u))
                        } else {
                            ((sw - 1).saturating_sub(v), u)
                        }
                    } else {
                        (
                            ((dx * sw) / dw.max(1)).min(sw - 1),
                            ((dy * sh) / dh.max(1)).min(sh - 1),
                        )
                    };
                    let si = (sy * sw + sx) * 4;
                    let di = dst_row + (ox + dx) * 4;
                    canvas.pixels[di] = self.frame_rgba[si];
                    canvas.pixels[di + 1] = self.frame_rgba[si + 1];
                    canvas.pixels[di + 2] = self.frame_rgba[si + 2];
                    canvas.pixels[di + 3] = 255;
                }
            }
            // Draw sleek iOS touch indicator right on the 3D phone glass so mouse taps & swipes are 1:1!
            if let Some((px, py)) = self.cursor_pos {
                let cx = ox as f32 + px.clamp(0.0, 1.0) * (dw as f32);
                let cy = oy as f32 + py.clamp(0.0, 1.0) * (dh as f32);
                let r = if self.pointer_down { 13.0 } else { 10.0 };
                let fill = if self.pointer_down {
                    Color::rgba(70, 210, 255, 165)
                } else {
                    Color::rgba(255, 255, 255, 70)
                };
                let ring = if self.pointer_down {
                    Color::rgba(255, 255, 255, 240)
                } else {
                    Color::rgba(255, 255, 255, 210)
                };
                canvas.fill_circle(cx, cy, r, fill);
                canvas.stroke_circle(cx, cy, r, 2.2, ring);
                canvas.fill_circle(cx, cy, 2.5, Color::WHITE);
            }
            return;
        }

        // Apple iOS 27 boot splash inside GTA VI's 3D phone while headless QEMU starts (~45-60s)
        canvas.fill_gradient_v(
            Rect::new(0.0, 0.0, canvas.width as f32, canvas.height as f32),
            Color::rgb(10, 14, 26),
            Color::rgb(4, 6, 14),
        );
        let cx = canvas.width as f32 * 0.5;
        let cy = canvas.height as f32 * 0.36;
        let pulse = (self.time * 2.5).sin() * 0.5 + 0.5;
        canvas.fill_circle(
            cx,
            cy,
            66.0 + pulse * 8.0,
            Color::rgba(56, 152, 255, (28.0 + pulse * 24.0) as u8),
        );
        canvas.fill_rounded_gradient_v(
            Rect::new(cx - 46.0, cy - 46.0, 92.0, 92.0),
            24.0,
            Color::rgb(48, 156, 255),
            Color::rgb(148, 72, 255),
        );
        canvas.draw_text_centered_shadow(
            "iOS",
            cx,
            cy - 18.0,
            3.0,
            Color::WHITE,
            Color::rgba(8, 16, 36, 200),
        );
        canvas.draw_text_centered(
            "27",
            cx,
            cy + 14.0,
            1.8,
            Color::rgb(220, 240, 255),
        );
        canvas.draw_text_centered_shadow(
            "HEADLESS VIRTUAL iPHONE",
            cx,
            cy + 88.0,
            1.65,
            Color::WHITE,
            Color::rgba(0, 0, 0, 200),
        );
        canvas.draw_text_centered(
            "ZERO WINDOWS • DIRECT GPU SHM",
            cx,
            cy + 116.0,
            1.1,
            Color::rgb(138, 212, 255),
        );

        let box_r = Rect::new(24.0, cy + 158.0, canvas.width as f32 - 48.0, 74.0);
        canvas.fill_rounded_rect(box_r, 14.0, Color::rgba(20, 30, 52, 220));
        canvas.stroke_rounded_rect(box_r, 14.0, 1.5, Color::rgba(92, 178, 255, 160));
        canvas.draw_text_centered(
            &self.status_line,
            cx,
            box_r.y + 28.0,
            1.05,
            Color::rgb(240, 246, 255),
        );

        canvas.draw_text_centered(
            "AUTO-LAUNCHES SUBWAY SURFERS",
            cx,
            canvas.height as f32 - 64.0,
            1.05,
            Color::rgba(190, 210, 240, 200),
        );
        canvas.draw_text_centered(
            "ARROWS SWIPE • A TAP • X HOME",
            cx,
            canvas.height as f32 - 42.0,
            1.05,
            Color::rgba(160, 185, 220, 180),
        );
    }
}

#[cfg(windows)]
mod shm {
    use std::ffi::c_void;
    use std::sync::atomic::{AtomicU32, Ordering};

    const FB_MAGIC: u32 = 0x5650_4846; // 'VPHF'
    const FB_HEADER: usize = 64;
    const FB_MAX_PIXELS: usize = 1024 * 2048 * 4;
    const IN_MAGIC: u32 = 0x5650_4849; // 'VPHI'

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct ShmInputEvent {
        kind: u32,
        id: u32,
        x: f32,
        y: f32,
    }

    #[repr(C)]
    struct ShmInputRing {
        magic: u32,
        write_idx: AtomicU32,
        read_idx: AtomicU32,
        _pad: u32,
        events: [ShmInputEvent; 64],
    }

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn OpenFileMappingW(access: u32, inherit: i32, name: *const u16) -> isize;
        fn MapViewOfFile(
            hmap: isize,
            access: u32,
            off_hi: u32,
            off_lo: u32,
            bytes: usize,
        ) -> *mut c_void;
        fn UnmapViewOfFile(base: *const c_void) -> i32;
        fn CloseHandle(h: isize) -> i32;
    }

    pub struct ShmClient {
        fb_h: isize,
        fb_ptr: *const u8,
        in_h: isize,
        in_ptr: *mut ShmInputRing,
    }

    unsafe impl Send for ShmClient {}

    impl ShmClient {
        pub fn new() -> Self {
            Self {
                fb_h: 0,
                fb_ptr: std::ptr::null(),
                in_h: 0,
                in_ptr: std::ptr::null_mut(),
            }
        }

        pub fn is_connected(&self) -> bool {
            !self.fb_ptr.is_null()
        }

        pub fn try_connect(&mut self) -> bool {
            if self.fb_ptr.is_null() {
                let name: Vec<u16> = "Local\\GTA6_VPhone_FB\0".encode_utf16().collect();
                let h = unsafe { OpenFileMappingW(0x0004, 0, name.as_ptr()) }; // FILE_MAP_READ
                if h != 0 {
                    let p = unsafe { MapViewOfFile(h, 0x0004, 0, 0, FB_HEADER + FB_MAX_PIXELS) }
                        as *const u8;
                    if !p.is_null() {
                        self.fb_h = h;
                        self.fb_ptr = p;
                    } else {
                        unsafe { CloseHandle(h) };
                    }
                }
            }
            if self.in_ptr.is_null() {
                let name: Vec<u16> = "Local\\GTA6_VPhone_Input\0".encode_utf16().collect();
                let h = unsafe { OpenFileMappingW(0x000F_001F, 0, name.as_ptr()) };
                if h != 0 {
                    let p = unsafe {
                        MapViewOfFile(h, 0x000F_001F, 0, 0, std::mem::size_of::<ShmInputRing>())
                    } as *mut ShmInputRing;
                    if !p.is_null() {
                        self.in_h = h;
                        self.in_ptr = p;
                    } else {
                        unsafe { CloseHandle(h) };
                    }
                }
            }
            !self.fb_ptr.is_null()
        }

        pub fn has_frames(&self) -> bool {
            if self.fb_ptr.is_null() {
                return false;
            }
            unsafe {
                let hdr = self.fb_ptr as *const AtomicU32;
                (*hdr).load(Ordering::Relaxed) == FB_MAGIC
                    && (*hdr.add(3)).load(Ordering::Acquire) > 0
            }
        }

        pub fn read_frame(&self, last_seq: u32, out_rgba: &mut Vec<u8>) -> Option<(u32, u32, u32)> {
            if self.fb_ptr.is_null() {
                return None;
            }
            unsafe {
                let hdr = self.fb_ptr as *const AtomicU32;
                if (*hdr).load(Ordering::Relaxed) != FB_MAGIC {
                    return None;
                }
                let seq = (*hdr.add(3)).load(Ordering::Acquire);
                if seq == 0 || seq == last_seq {
                    return None;
                }
                let w = (*hdr.add(1)).load(Ordering::Relaxed);
                let h = (*hdr.add(2)).load(Ordering::Relaxed);
                let bytes = (w as usize).checked_mul(h as usize)?.checked_mul(4)?;
                if bytes == 0 || bytes > FB_MAX_PIXELS {
                    return None;
                }
                if out_rgba.len() != bytes {
                    out_rgba.resize(bytes, 255);
                }
                let src = std::slice::from_raw_parts(self.fb_ptr.add(FB_HEADER), bytes);
                // Convert BGRA -> RGBA in one linear pass
                for (s, d) in src.chunks_exact(4).zip(out_rgba.chunks_exact_mut(4)) {
                    d[0] = s[2];
                    d[1] = s[1];
                    d[2] = s[0];
                    d[3] = 255;
                }
                Some((w, h, seq))
            }
        }

        pub fn push_touch(&self, slot: u32, x: f32, y: f32, down: bool) {
            if self.in_ptr.is_null() {
                return;
            }
            unsafe {
                let ring = &mut *self.in_ptr;
                if ring.magic != IN_MAGIC {
                    return;
                }
                let w = ring.write_idx.load(Ordering::Relaxed);
                let r = ring.read_idx.load(Ordering::Acquire);
                if w.wrapping_sub(r) >= 63 {
                    return;
                }
                ring.events[(w as usize) & 63] = ShmInputEvent {
                    kind: if down { 0 } else { 1 },
                    id: slot,
                    x,
                    y,
                };
                ring.write_idx.store(w.wrapping_add(1), Ordering::Release);
            }
        }

        pub fn push_key(&self, hid_usage: u16, down: bool) {
            if self.in_ptr.is_null() {
                return;
            }
            unsafe {
                let ring = &mut *self.in_ptr;
                if ring.magic != IN_MAGIC {
                    return;
                }
                let w = ring.write_idx.load(Ordering::Relaxed);
                let r = ring.read_idx.load(Ordering::Acquire);
                if w.wrapping_sub(r) >= 63 {
                    return;
                }
                ring.events[(w as usize) & 63] = ShmInputEvent {
                    kind: if down { 2 } else { 3 },
                    id: u32::from(hid_usage),
                    x: 0.0,
                    y: 0.0,
                };
                ring.write_idx.store(w.wrapping_add(1), Ordering::Release);
            }
        }
    }

    impl Drop for ShmClient {
        fn drop(&mut self) {
            if !self.fb_ptr.is_null() {
                unsafe { UnmapViewOfFile(self.fb_ptr as *const c_void) };
            }
            if self.fb_h != 0 {
                unsafe { CloseHandle(self.fb_h) };
            }
            if !self.in_ptr.is_null() {
                unsafe { UnmapViewOfFile(self.in_ptr as *const c_void) };
            }
            if self.in_h != 0 {
                unsafe { CloseHandle(self.in_h) };
            }
        }
    }
}

#[cfg(not(windows))]
mod shm {
    pub struct ShmClient;
    impl ShmClient {
        pub fn new() -> Self { Self }
        pub fn is_connected(&self) -> bool { false }
        pub fn try_connect(&mut self) -> bool { false }
        pub fn has_frames(&self) -> bool { false }
        pub fn read_frame(&self, _seq: u32, _out: &mut Vec<u8>) -> Option<(u32, u32, u32)> { None }
        pub fn push_touch(&self, _slot: u32, _x: f32, _y: f32, _down: bool) {}
        pub fn push_key(&self, _hid_usage: u16, _down: bool) {}
    }
}
