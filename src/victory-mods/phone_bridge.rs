// SPDX-License-Identifier: GPL-3.0-or-later
// Pocket-iOS change for LarpCity (larpcity/larp, GPL-3.0-or-later). See LICENSING.md.
//! GTA VI script-thread bridge for the Vice Play Phone Arcade mod.
//!
//! Polls lightweight read-only game natives on the script thread (phone active
//! state, in-game clock, vehicle state) and exposes them as lock-free atomics
//! for `victory-gpu` and `victory-phone`.

use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU32, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Mutex, OnceLock};

use crate::hooks::Hook;
use crate::natives;
use crate::pedpool;

/// `ComputeAttachedWorldMatrix(Matrix34* out_mat34, CEntity* child, bool flag) -> bool`.
/// Called every frame for attached props (including Lucia's 3D smartphone `P0058_Smartphone_iFruit`)
/// right before `CEntity::SetMatrix`, without modifying Lucia's hand bone IK.
const ATTACH_MTX_RVA: usize = 0x04FA_A1E0;
const ATTACH_MTX_PROLOGUE: [u8; 19] = [
    0x56, // push rsi
    0x57, // push rdi
    0x53, // push rbx
    0x48, 0x81, 0xEC, 0x10, 0x01, 0x00, 0x00, // sub rsp, 0x110
    0xC5, 0x78, 0x29, 0xA4, 0x24, 0x00, 0x01, 0x00, 0x00, // vmovaps [rsp+0x100], xmm12
];

type AttachMtxFn = unsafe extern "system" fn(*mut f32, usize, u8) -> u8;

static ATTACH_MTX_HOOK: OnceLock<Hook> = OnceLock::new();
static ATTACH_MTX_ORIG: AtomicUsize = AtomicUsize::new(0);
static PHONE_ENTITY_PTR: AtomicUsize = AtomicUsize::new(0);
static PHONE_LANDSCAPE_T: AtomicU32 = AtomicU32::new(0);
static LAST_PHONE_SCAN_MS: AtomicU64 = AtomicU64::new(0);

static WORLD_READY: AtomicBool = AtomicBool::new(false);
static PHONE_IS_UP: AtomicBool = AtomicBool::new(false);
static IN_VEHICLE: AtomicBool = AtomicBool::new(false);
static WANT_SELFIE_CAM: AtomicBool = AtomicBool::new(false);
static SELFIE_CAM_HANDLE: AtomicI32 = AtomicI32::new(-1);
/// Packed `(hours << 8) | minutes`, defaulting to 12:00 until read.
static GAME_CLOCK: AtomicU32 = AtomicU32::new((12 << 8) | 0);
/// Player world position (x east, y north, z up; metres) as f32 bits, plus a validity flag.
static PLAYER_X: AtomicU32 = AtomicU32::new(0);
static PLAYER_Y: AtomicU32 = AtomicU32::new(0);
static PLAYER_Z: AtomicU32 = AtomicU32::new(0);
static PLAYER_POS_OK: AtomicBool = AtomicBool::new(false);
static LAST_POLL_MS: AtomicU64 = AtomicU64::new(0);
static LAST_TAP_FILE_CHECK_MS: AtomicU64 = AtomicU64::new(0);

/// Installs the verified startup hook on `ComputeAttachedWorldMatrix` so ONLY
/// the player's 3D smartphone prop can rotate smoothly into true 3D landscape
/// mode during Geometry Dash (and back to portrait everywhere else).
pub(crate) fn install_landscape_hook(image_base: usize, image_size: usize) {
    if ATTACH_MTX_ORIG.load(Ordering::Acquire) != 0
        || image_base == 0
        || image_size <= ATTACH_MTX_RVA + ATTACH_MTX_PROLOGUE.len()
    {
        return;
    }
    let target = image_base + ATTACH_MTX_RVA;
    // SAFETY: called from `scriptvm::install` after image mapping and before
    // `spawn_main`, with exact pre-verified position-independent 19-byte prologue.
    match unsafe {
        Hook::install_verified(
            "phone_attach_mtx",
            target,
            attach_mtx_detour as *const () as usize,
            &ATTACH_MTX_PROLOGUE,
        )
    } {
        Ok(hook) => {
            ATTACH_MTX_ORIG.store(hook.trampoline(), Ordering::Release);
            let _ = ATTACH_MTX_HOOK.set(hook);
            log_event("phone_bridge: installed 3D landscape attachment transform hook (0x04FAA1E0)");
        }
        Err(err) => {
            tracing::warn!(error = %err, "phone_bridge: 3D landscape hook skipped");
            log_event(&format!("phone_bridge: 3D landscape hook skipped: {err}"));
        }
    }
}

/// Disabled: `CREATE_CAMERA` with hash arg crashed GTA VI; keeping no-op until real
/// GTA VI native Camera app bridge is wired.
pub fn set_selfie_camera(_enabled: bool) {
    WANT_SELFIE_CAM.store(false, Ordering::Release);
}

/// Runs on the script thread every frame to maintain GTA VI's real 3D Selfie Camera.
fn tick_selfie_camera(image: usize, ped: [u64; 2]) {
    let want = WANT_SELFIE_CAM.load(Ordering::Acquire);
    let mut handle = SELFIE_CAM_HANDLE.load(Ordering::Acquire);

    if !want {
        if handle != -1 {
            let mut rargs = [0u64, 1, 250, 1, 0, 0];
            let _ = natives::call(image, "RENDER_SCRIPT_CAMS", &mut rargs, 0);
            let mut dargs = [handle as u32 as u64, 0];
            let _ = natives::call(image, "DESTROY_CAM", &mut dargs, 0);
            SELFIE_CAM_HANDLE.store(-1, Ordering::Release);
            log_event("phone_bridge: disabled real 3D GTA VI Selfie Camera");
        }
        return;
    }

    if !natives::is_bound("CREATE_CAMERA")
        || !natives::is_bound("SET_CAM_COORD")
        || !natives::is_bound("POINT_CAM_AT_COORD")
        || !natives::is_bound("RENDER_SCRIPT_CAMS")
    {
        return;
    }

    if handle == -1 {
        // joaat("DEFAULT_SCRIPTED_CAMERA") = 0x019286A9
        let mut cargs = [0x0192_86A9u64, 1];
        if let Some(ret) = natives::call(image, "CREATE_CAMERA", &mut cargs, 1) {
            let new_h = ret[0] as i32;
            if new_h != -1 && new_h != 0 {
                handle = new_h;
                SELFIE_CAM_HANDLE.store(handle, Ordering::Release);
                let mut fargs = [handle as u32 as u64, 52.0_f32.to_bits() as u64];
                let _ = natives::call(image, "SET_CAM_FOV", &mut fargs, 0);
                let mut aargs = [handle as u32 as u64, 1];
                let _ = natives::call(image, "SET_CAM_ACTIVE", &mut aargs, 0);
                let mut rargs = [1u64, 1, 250, 1, 0, 0];
                let _ = natives::call(image, "RENDER_SCRIPT_CAMS", &mut rargs, 0);
                log_event(&format!(
                    "phone_bridge: enabled real 3D GTA VI Selfie Camera (handle={handle})"
                ));
            }
        }
    }

    if handle == -1 {
        return;
    }

    // Position the selfie camera 1.15m in front of the player's face, pointing at their eyes.
    let mut pos_args = [ped[0], ped[1], 1];
    let Some(pos_ret) = natives::call(image, "GET_ENTITY_COORDS", &mut pos_args, 2) else {
        return;
    };
    let px = f32::from_bits(pos_ret[0] as u32);
    let py = f32::from_bits((pos_ret[0] >> 32) as u32);
    let pz = f32::from_bits(pos_ret[1] as u32);
    if !px.is_finite() || !py.is_finite() || !pz.is_finite() {
        return;
    }

    let mut fwd_args = [ped[0], ped[1]];
    let Some(fwd_ret) = natives::call(image, "GET_ENTITY_FORWARD_VECTOR", &mut fwd_args, 2) else {
        return;
    };
    let fx = f32::from_bits(fwd_ret[0] as u32);
    let fy = f32::from_bits((fwd_ret[0] >> 32) as u32);
    let flen = (fx * fx + fy * fy).sqrt();
    if !flen.is_finite() || flen < 0.01 {
        return;
    }
    let fx = fx / flen;
    let fy = fy / flen;
    // Right vector in XY plane
    let rx = fy;
    let ry = -fx;

    let cam_x = px + fx * 1.15 - rx * 0.14;
    let cam_y = py + fy * 1.15 - ry * 0.14;
    let cam_z = pz + 0.64;

    let look_x = px;
    let look_y = py;
    let look_z = pz + 0.56;

    let mut sc_args = [
        handle as u32 as u64,
        crate::scriptvm::pack_xy(cam_x, cam_y),
        cam_z.to_bits() as u64,
        0,
    ];
    let _ = natives::call(image, "SET_CAM_COORD", &mut sc_args, 0);

    let mut pc_args = [
        handle as u32 as u64,
        crate::scriptvm::pack_xy(look_x, look_y),
        look_z.to_bits() as u64,
    ];
    let _ = natives::call(image, "POINT_CAM_AT_COORD", &mut pc_args, 0);
}

/// Sets the smooth 3D landscape blend factor (`0.0` = portrait, `1.0` = 90° CCW landscape).
pub fn set_landscape_progress(t: f32) {
    let clamped = if t.is_finite() { t.clamp(0.0, 1.0) } else { 0.0 };
    PHONE_LANDSCAPE_T.store(clamped.to_bits(), Ordering::Release);
}

/// Current smooth 3D landscape blend factor (`0.0`..=`1.0`).
pub fn landscape_progress() -> f32 {
    f32::from_bits(PHONE_LANDSCAPE_T.load(Ordering::Acquire))
}

/// Detour for `ComputeAttachedWorldMatrix(out_mat34, entity, flag)`.
/// Zero-cost pass-through for every entity except the live smartphone while
/// Geometry Dash 3D landscape mode is active (`t > 0`).
unsafe extern "system" fn attach_mtx_detour(out_mat34: *mut f32, entity: usize, flag: u8) -> u8 {
    let orig_addr = ATTACH_MTX_ORIG.load(Ordering::Acquire);
    if orig_addr == 0 {
        return 0;
    }
    // SAFETY: trampoline built by `Hook::install_verified`.
    let orig: AttachMtxFn = unsafe { std::mem::transmute(orig_addr) };
    let ok = unsafe { orig(out_mat34, entity, flag) };
    if ok == 0 || out_mat34.is_null() {
        return ok;
    }
    let phone_ptr = PHONE_ENTITY_PTR.load(Ordering::Acquire);
    if phone_ptr == 0 || entity != phone_ptr {
        return ok;
    }
    let t = f32::from_bits(PHONE_LANDSCAPE_T.load(Ordering::Acquire));
    if t <= 0.0005 {
        return ok;
    }

    // Smoothstep ease for buttery 90° rotation into landscape and back to portrait
    let s = (t * t * (3.0 - 2.0 * t)).clamp(0.0, 1.0);
    let theta = std::f32::consts::FRAC_PI_2 * s;
    let (sn, cs) = theta.sin_cos();

    // SAFETY: `out_mat34` is the caller's 64-byte `Matrix34` buffer (`r0, r1, r2, pos`).
    // We preserve all four `w` lanes (`[3], [7], [11], [15]`) untouched — `[15]` carries
    // GTA VI's packed sector coordinates!
    unsafe {
        let r0 = [
            out_mat34.add(0).read(),
            out_mat34.add(1).read(),
            out_mat34.add(2).read(),
        ];
        let r1 = [
            out_mat34.add(4).read(),
            out_mat34.add(5).read(),
            out_mat34.add(6).read(),
        ];
        let r2 = [
            out_mat34.add(8).read(),
            out_mat34.add(9).read(),
            out_mat34.add(10).read(),
        ];
        let pos = [
            out_mat34.add(12).read(),
            out_mat34.add(13).read(),
            out_mat34.add(14).read(),
        ];

        // Sanity guard against degenerate/NaN matrices
        if !r0[0].is_finite() || !r1[0].is_finite() || !r2[0].is_finite() || !pos[0].is_finite() {
            return ok;
        }

        // Rotate (r0=Right, r2=Up) by +90° CCW in the exact screen plane around r1 (Normal).
        // Earpiece (+r2) rotates cleanly to LEFT (-r0), port (-r2) to RIGHT (+r0),
        // while screen normal r1 remains 100% locked facing the camera!
        let nr0 = [
            cs * r0[0] + sn * r2[0],
            cs * r0[1] + sn * r2[1],
            cs * r0[2] + sn * r2[2],
        ];
        let nr2 = [
            -sn * r0[0] + cs * r2[0],
            -sn * r0[1] + cs * r2[1],
            -sn * r0[2] + cs * r2[2],
        ];

        // Gentle camera-facing offset in the phone's portrait frame:
        //   - pull slightly toward camera (-r1) so Lucia's thumb & hand stay cleanly
        //     behind the rotated glass with zero clipping and comfortable widescreen framing!
        //   - shift slightly left (-r0) to center the landscape smartphone in the viewport!
        let off_right = -0.028 * s;
        let off_depth = -0.068 * s;
        let off_up = 0.014 * s;
        let npos = [
            pos[0] + r0[0] * off_right + r1[0] * off_depth + r2[0] * off_up,
            pos[1] + r0[1] * off_right + r1[1] * off_depth + r2[1] * off_up,
            pos[2] + r0[2] * off_right + r1[2] * off_depth + r2[2] * off_up,
        ];

        out_mat34.add(0).write(nr0[0]);
        out_mat34.add(1).write(nr0[1]);
        out_mat34.add(2).write(nr0[2]);
        out_mat34.add(8).write(nr2[0]);
        out_mat34.add(9).write(nr2[1]);
        out_mat34.add(10).write(nr2[2]);
        out_mat34.add(12).write(npos[0]);
        out_mat34.add(13).write(npos[1]);
        out_mat34.add(14).write(npos[2]);
    }
    ok
}

#[derive(Clone)]
struct ActiveTap {
    hash: u32,
    until_ms: u64,
}

static ACTIVE_TAPS: Mutex<Vec<ActiveTap>> = Mutex::new(Vec::new());

const POLL_INTERVAL_MS: u64 = 50;

/// Jenkins one-at-a-time hash matching RAGE/GTA VI `Joaat` (ASCII lowercased).
pub fn joaat(s: &str) -> u32 {
    let mut hash: u32 = 0;
    for &b in s.as_bytes() {
        hash = hash.wrapping_add(u32::from(b.to_ascii_lowercase()));
        hash = hash.wrapping_add(hash << 10);
        hash ^= hash >> 6;
    }
    hash = hash.wrapping_add(hash << 3);
    hash ^= hash >> 11;
    hash = hash.wrapping_add(hash << 15);
    hash
}

/// Queue a GTA VI control action tap (e.g. `"INPUT_PHONE"`, `80` ms) to be
/// driven on the script thread via `SET_CONTROL_VALUE_NEXT_FRAME`.
pub fn request_tap(action: &str, dur_ms: u64) {
    let hash = joaat(action);
    let until_ms = now_ms().saturating_add(dur_ms.clamp(16, 2000));
    if let Ok(mut taps) = ACTIVE_TAPS.lock() {
        taps.push(ActiveTap { hash, until_ms });
    }
    log_event(&format!(
        "phone_bridge: queued tap {action} (hash=0x{hash:08X}) for {dur_ms}ms"
    ));
}

/// True once the player ped exists in the loaded GTA VI world.
pub fn world_ready() -> bool {
    WORLD_READY.load(Ordering::Relaxed)
}

/// True while the player ped is actively holding up the in-game GTA VI phone.
pub fn phone_is_up() -> bool {
    PHONE_IS_UP.load(Ordering::Relaxed)
}

/// True while the player ped is inside any vehicle.
pub fn in_vehicle() -> bool {
    IN_VEHICLE.load(Ordering::Relaxed)
}

/// The player's live world position `[x, y, z]` in metres, if known.
pub fn player_pos() -> Option<[f32; 3]> {
    PLAYER_POS_OK.load(Ordering::Acquire).then(|| {
        [
            f32::from_bits(PLAYER_X.load(Ordering::Relaxed)),
            f32::from_bits(PLAYER_Y.load(Ordering::Relaxed)),
            f32::from_bits(PLAYER_Z.load(Ordering::Relaxed)),
        ]
    })
}

/// Current GTA VI in-game clock `(hours, minutes)`.
pub fn game_clock() -> (u8, u8) {
    let packed = GAME_CLOCK.load(Ordering::Relaxed);
    (((packed >> 8) & 0xFF) as u8, (packed & 0xFF) as u8)
}

fn now_ms() -> u64 {
    static START: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
    START
        .get_or_init(std::time::Instant::now)
        .elapsed()
        .as_millis() as u64
}

fn log_event(msg: &str) {
    crate::scan::log(msg);
    if let Ok(path) = std::env::var("VICTORY_PHONE_LOG")
        && !path.is_empty()
    {
        use std::io::Write;
        if let Ok(mut f) = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&path)
        {
            let _ = writeln!(f, "[{:7.2}s] {msg}", now_ms() as f64 / 1000.0);
        }
    }
}

/// Called from `scriptvm::maybe_tick` on a genuine GTA VI script thread.
pub fn script_thread_tick(image: usize) {
    let now = now_ms();

    // Check optional command file (`VICTORY_PHONE_TAP_FILE`) for automated control taps
    // such as `INPUT_PHONE 80` or `INPUT_CELLPHONE_DOWN 80`.
    let last_chk = LAST_TAP_FILE_CHECK_MS.load(Ordering::Relaxed);
    if now.saturating_sub(last_chk) >= 120 {
        LAST_TAP_FILE_CHECK_MS.store(now, Ordering::Relaxed);
        if let Ok(path) = std::env::var("VICTORY_PHONE_TAP_FILE")
            && !path.is_empty()
            && let Ok(text) = std::fs::read_to_string(&path)
        {
            let _ = std::fs::remove_file(&path);
            for line in text.lines() {
                let mut parts = line.split_whitespace();
                if let Some(action) = parts.next() {
                    let dur = parts
                        .next()
                        .and_then(|d| d.parse::<u64>().ok())
                        .unwrap_or(80);
                    request_tap(action, dur);
                }
            }
        }
    }

    // Drive active control taps every script tick via SET_CONTROL_VALUE_NEXT_FRAME.
    if natives::is_bound("SET_CONTROL_VALUE_NEXT_FRAME") {
        let hashes: Vec<u32> = if let Ok(mut taps) = ACTIVE_TAPS.lock() {
            taps.retain(|t| now < t.until_ms);
            taps.iter().map(|t| t.hash).collect()
        } else {
            Vec::new()
        };
        for hash in hashes {
            let one_f32 = 1.0_f32.to_bits() as u64;
            let mut args = [0u64, u64::from(hash), one_f32];
            let _ = natives::call(image, "SET_CONTROL_VALUE_NEXT_FRAME", &mut args, 1);
        }
    }

    // Update real 3D GTA VI Script Selfie Camera every script frame when active (60 FPS smooth tracking)
    if WANT_SELFIE_CAM.load(Ordering::Acquire) || SELFIE_CAM_HANDLE.load(Ordering::Acquire) != -1 {
        if let Some(ped) = pedpool::player_ped_ref(image) {
            tick_selfie_camera(image, ped);
        }
    }

    let last = LAST_POLL_MS.load(Ordering::Relaxed);
    if now.saturating_sub(last) < POLL_INTERVAL_MS {
        return;
    }
    LAST_POLL_MS.store(now, Ordering::Relaxed);

    let Some(ped) = pedpool::player_ped_ref(image) else {
        return;
    };

    if !WORLD_READY.swap(true, Ordering::Release) {
        log_event(&format!(
            "phone_bridge: world ready (player ped {:016X}:{:016X}, phone_native={}, set_ctrl={})",
            ped[0],
            ped[1],
            natives::is_bound("IS_PED_RUNNING_MOBILE_PHONE_TASK"),
            natives::is_bound("SET_CONTROL_VALUE_NEXT_FRAME")
        ));
    }

    // Poll in-game phone task state: IS_PED_RUNNING_MOBILE_PHONE_TASK(ped, false)
    if natives::is_bound("IS_PED_RUNNING_MOBILE_PHONE_TASK") {
        let mut args = [ped[0], ped[1], 0];
        if let Some(ret) = natives::call(image, "IS_PED_RUNNING_MOBILE_PHONE_TASK", &mut args, 1) {
            let up = (ret[0] & 0xFF) != 0;
            let prev = PHONE_IS_UP.swap(up, Ordering::AcqRel);
            if up != prev {
                let (h, m) = game_clock();
                log_event(&format!(
                    "phone_bridge: phone_is_up changed {} -> {} (clock {:02}:{:02})",
                    prev, up, h, m
                ));
                if !up {
                    PHONE_ENTITY_PTR.store(0, Ordering::Release);
                    PHONE_LANDSCAPE_T.store(0, Ordering::Release);
                } else {
                    LAST_PHONE_SCAN_MS.store(0, Ordering::Relaxed);
                }
            }
            if up {
                let cur_ptr = PHONE_ENTITY_PTR.load(Ordering::Acquire);
                let scan_interval = if cur_ptr == 0 { 120 } else { 600 };
                let last_scan = LAST_PHONE_SCAN_MS.load(Ordering::Relaxed);
                if now.saturating_sub(last_scan) >= scan_interval {
                    LAST_PHONE_SCAN_MS.store(now, Ordering::Relaxed);
                    if let Some(phone_ptr) = pedpool::find_smartphone_object(image) {
                        if phone_ptr != cur_ptr {
                            PHONE_ENTITY_PTR.store(phone_ptr, Ordering::Release);
                            log_event(&format!(
                                "phone_bridge: tracked 3D smartphone object 0x{phone_ptr:X}"
                            ));
                        }
                    }
                }
            }
        }
    }

    // Poll the player's world position (the same CEntity read the Buns menu's
    // teleport and no-clip use) so the virtual iPhone's GPS can follow the player.
    if let Some(ped_ptr) = pedpool::player_ped(image)
        && let Some(p) = pedpool::entity_world_pos_raw(image, ped_ptr)
        && p.iter().all(|v| v.is_finite())
    {
        PLAYER_X.store(p[0].to_bits(), Ordering::Relaxed);
        PLAYER_Y.store(p[1].to_bits(), Ordering::Relaxed);
        PLAYER_Z.store(p[2].to_bits(), Ordering::Relaxed);
        PLAYER_POS_OK.store(true, Ordering::Release);
    }

    // Poll in-vehicle state.
    if natives::is_bound("IS_PED_IN_ANY_VEHICLE") {
        let mut args = [ped[0], ped[1], 0, 0, 0];
        if let Some(ret) = natives::call(image, "IS_PED_IN_ANY_VEHICLE", &mut args, 1) {
            IN_VEHICLE.store((ret[0] & 0xFF) != 0, Ordering::Relaxed);
        }
    }

    // Poll in-game clock.
    if natives::is_bound("GET_CLOCK_HOURS") && natives::is_bound("GET_CLOCK_MINUTES") {
        let mut a1 = [];
        let mut a2 = [];
        if let (Some(rh), Some(rm)) = (
            natives::call(image, "GET_CLOCK_HOURS", &mut a1, 1),
            natives::call(image, "GET_CLOCK_MINUTES", &mut a2, 1),
        ) {
            let h = (rh[0] as u32) % 24;
            let m = (rm[0] as u32) % 60;
            GAME_CLOCK.store((h << 8) | m, Ordering::Relaxed);
        }
    }
}
