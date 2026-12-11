// SPDX-License-Identifier: GPL-3.0-or-later
// Pocket-iOS change for LarpCity (larpcity/larp, GPL-3.0-or-later). See LICENSING.md.
//! Live GTA VI World -> Virtual iOS 27 Camera (vsock port 1338) bridge.
//!
//! When Pocket-iOS is open on GTA VI's 3D smartphone, captures a clean,
//! unobstructed 16:9 crop of GTA VI's live rendered scene (`shown.texture`)
//! into a 1280x720 BGRA frame at ~24 FPS via a zero-stall async D3D12 compute
//! shader + 3-slot readback ring, and streams it to iOS 27's `vphoned_vcam`
//! (`vsock` port 1338) for both Back (`cam=0`) and mirrored Front/Selfie
//! (`cam=1`) cameras.
//!
//! Photos and H.264 videos taken inside iOS 27's real Camera.app save directly
//! into iOS 27's Photos.app!

use std::io::{Read, Write};
use std::net::TcpStream;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// True while an `F11` video recording from GTA VI's real native Camera app is actually recording.
/// Updated right when `volume-down` starts/stops recording so the red HUD dot is 100% in sync!
pub(crate) static NATIVE_CAM_RECORDING: AtomicBool = AtomicBool::new(false);
/// Brief fullscreen capture boost around `F9` photo or `F11` start/stop so iOS 27 Camera.app receives fresh frames.
static NATIVE_PHOTO_BOOST_UNTIL_MS: std::sync::atomic::AtomicU64 =
    std::sync::atomic::AtomicU64::new(0);
/// Epoch ms when the white F9 shutter flash ends (200ms smooth fade).
static FLASH_UNTIL_MS: std::sync::atomic::AtomicU64 =
    std::sync::atomic::AtomicU64::new(0);
/// Prevents overlapping F9/F11 actions (drops duplicate spam while an action is already running).
static CAM_ACTION_BUSY: AtomicBool = AtomicBool::new(false);
/// True once `com.apple.camera` has been launched at least once and is still in the foreground.
static CAMERA_APP_READY: AtomicBool = AtomicBool::new(false);
/// True if the user opened Pocket-iOS since the last Camera.app launch (so Camera.app may be on a modal/other mode and should be cleanly restarted).
static CAMERA_APP_DIRTY: AtomicBool = AtomicBool::new(false);
/// Known mode of `Camera.app` while `CAMERA_APP_READY` is true: false = Photo, true = Video.
static CAMERA_IN_VIDEO_MODE: AtomicBool = AtomicBool::new(false);

/// Called when the user opens Pocket-iOS on the 3D phone (so they may switch to Photos.app or another app).
pub(crate) fn mark_camera_dirty() {
    CAMERA_APP_READY.store(false, Ordering::Release);
    CAMERA_APP_DIRTY.store(true, Ordering::Release);
}

#[cfg(windows)]
fn audio_cue(freq: u32, ms: u32) {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn Beep(dw_freq: u32, dw_duration: u32) -> i32;
    }
    unsafe {
        let _ = Beep(freq, ms);
    }
}

#[cfg(not(windows))]
fn audio_cue(_freq: u32, _ms: u32) {}

fn epoch_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

pub(crate) fn vphoned_rpc_resp(method: &str, params_json: &str) -> Option<String> {
    let port: u16 = std::env::var("VPHONE_VSOCK_PORT")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(4456);
    let mut stream = TcpStream::connect_timeout(
        &std::net::SocketAddr::from(([127, 0, 0, 1], port)),
        Duration::from_millis(500),
    )
    .ok()?;
    let _ = stream.set_nodelay(true);
    let _ = stream.set_read_timeout(Some(Duration::from_secs(20)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(3)));
    stream.write_all(b"CONNECT 1339\n").ok()?;
    let mut line = Vec::with_capacity(32);
    let mut b = [0u8; 1];
    while line.len() < 64 {
        stream.read_exact(&mut b).ok()?;
        line.push(b[0]);
        if b[0] == b'\n' {
            break;
        }
    }
    if !line.starts_with(b"OK ") {
        return None;
    }
    let body = format!(
        "{{\"method\":\"{}\",\"params\":{},\"id\":1}}",
        method, params_json
    );
    let req = format!(
        "POST /v1/rpc HTTP/1.1\r\nHost: localhost\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
        body.len(),
        body
    );
    stream.write_all(req.as_bytes()).ok()?;

    // Parse HTTP Content-Length and return immediately once the full body arrives
    // (never block waiting for EOF on keep-alive sockets!).
    let mut buf = Vec::with_capacity(4096);
    let mut tmp = [0u8; 2048];
    let mut header_end: Option<usize> = None;
    let mut content_len: Option<usize> = None;
    loop {
        match stream.read(&mut tmp) {
            Ok(0) => break,
            Ok(n) => {
                buf.extend_from_slice(&tmp[..n]);
                if header_end.is_none() {
                    if let Some(pos) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
                        let hend = pos + 4;
                        header_end = Some(hend);
                        let hdr_str = String::from_utf8_lossy(&buf[..pos]);
                        for hline in hdr_str.lines() {
                            if let Some((k, v)) = hline.split_once(':') {
                                if k.trim().eq_ignore_ascii_case("content-length") {
                                    content_len = v.trim().parse::<usize>().ok();
                                }
                            }
                        }
                    }
                }
                if let (Some(hend), Some(clen)) = (header_end, content_len) {
                    if buf.len() >= hend + clen {
                        buf.truncate(hend + clen);
                        break;
                    }
                }
                if buf.len() > 256 * 1024 {
                    break;
                }
            }
            Err(_) => break,
        }
    }
    if buf.is_empty() {
        return None;
    }
    Some(String::from_utf8_lossy(&buf).into_owned())
}

pub(crate) fn vphoned_rpc(method: &str, params_json: &str) -> bool {
    vphoned_rpc_resp(method, params_json).is_some()
}

fn norm_tap(x: f32, y: f32) -> bool {
    let params = format!(
        "{{\"normalized\":true,\"events\":[{{\"phase\":\"down\",\"x\":{x:.3},\"y\":{y:.3},\"delay_ms\":0}},{{\"phase\":\"up\",\"x\":{x:.3},\"y\":{y:.3},\"delay_ms\":60}}]}}"
    );
    vphoned_rpc("input.touch_sequence", &params)
}

/// Ensures `com.apple.camera` is open and in the exact target mode (`Photo` or `Video`)
/// using verified `input.touch_sequence` (`normalized: true`) taps (~90ms each, zero `ui.tree` lag!):
/// - Cold launch (first F9/F11 or after opening Pocket-iOS):
///   terminates any stale Camera.app (e.g. stuck on Photo preview modal) + fresh launches `com.apple.camera`
///   (guaranteed on `Photo`), then taps the `VIDEO` pill `(0.320, 0.935)` if `want_video` is true.
/// - Warm (already in Camera.app):
///   0 mode taps if already in target mode (INSTANT ~90ms!), or 1 exact pill tap between Photo <-> Video!
fn ensure_camera_open_and_mode(want_video: bool) -> bool {
    if !CAMERA_APP_READY.load(Ordering::Acquire) {
        // Immediate subtle tick so the user knows F9/F11 registered while Camera.app cold-starts (~6-8s once)
        audio_cue(600, 35);
        // Keep streaming fresh 15 FPS frames during cold launch so Camera.app viewfinder isn't black
        NATIVE_PHOTO_BOOST_UNTIL_MS.store(epoch_ms() + 14_000, Ordering::Release);
        let _ = vphoned_rpc("input.button", "{\"name\":\"wake\"}");
        let _ = vphoned_rpc("screen.unlock", "{}");
        // Only terminate stale Camera.app if the user opened Pocket-iOS earlier (saves ~3s on first launch!)
        if CAMERA_APP_DIRTY.swap(false, Ordering::AcqRel) {
            let _ = vphoned_rpc("apps.terminate", "{\"bundle_id\":\"com.apple.camera\"}");
            std::thread::sleep(Duration::from_millis(250));
        }
        if !vphoned_rpc("apps.launch", "{\"bundle_id\":\"com.apple.camera\"}") {
            return false;
        }
        // Give Camera.app ~1.2s to finish presenting its live viewfinder after launch returns
        std::thread::sleep(Duration::from_millis(1200));
        CAMERA_APP_READY.store(true, Ordering::Release);
        CAMERA_IN_VIDEO_MODE.store(false, Ordering::Release);
    }

    let cur_video = CAMERA_IN_VIDEO_MODE.load(Ordering::Acquire);
    if cur_video != want_video {
        if want_video {
            // Photo -> Video: exact tap on the VIDEO pill (left of PHOTO)
            let _ = norm_tap(0.320, 0.935);
        } else {
            // Video -> Photo: exact tap on the PHOTO pill (right of VIDEO)
            let _ = norm_tap(0.680, 0.935);
        }
        std::thread::sleep(Duration::from_millis(650));
        CAMERA_IN_VIDEO_MODE.store(want_video, Ordering::Release);
    }
    true
}

/// Snaps a real GTA VI Camera photo (Rear or Front Selfie!) straight into
/// iOS 27's real Photos.app Camera Roll using exact shutter tap `(0.500, 0.835)`.
pub(crate) fn trigger_native_photo() {
    if CAM_ACTION_BUSY
        .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
        .is_err()
    {
        return;
    }
    NATIVE_PHOTO_BOOST_UNTIL_MS.store(epoch_ms() + 3000, Ordering::Release);
    std::thread::spawn(|| {
        struct ResetBusy;
        impl Drop for ResetBusy {
            fn drop(&mut self) {
                CAM_ACTION_BUSY.store(false, Ordering::Release);
            }
        }
        let _reset = ResetBusy;
        if !ensure_camera_open_and_mode(false) {
            tracing::warn!("vphone_camera: F9 could not reach vphoned (is iOS 27 still booting?)");
            audio_cue(300, 140);
            return;
        }
        if norm_tap(0.500, 0.835) {
            FLASH_UNTIL_MS.store(epoch_ms() + 200, Ordering::Release);
            audio_cue(1400, 60);
            tracing::info!("vphone_camera: snapped real GTA VI Camera photo -> iOS 27 Photos.app");
        } else {
            audio_cue(300, 140);
        }
    });
}

/// Starts or stops a real 1280x720 H.264 `.MOV` video recording directly inside
/// iOS 27's native Camera.app (exact `VIDEO` pill tap + shutter tap `(0.500, 0.835)`)
/// -> saved straight into iOS 27's Photos.app Camera Roll!
pub(crate) fn toggle_native_video() {
    if CAM_ACTION_BUSY
        .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
        .is_err()
    {
        return;
    }
    let currently_recording = NATIVE_CAM_RECORDING.load(Ordering::Acquire);
    if !currently_recording {
        // Boost capture immediately so fresh 15 FPS frames are flowing before recording starts
        NATIVE_PHOTO_BOOST_UNTIL_MS.store(epoch_ms() + 5000, Ordering::Release);
        std::thread::spawn(|| {
            struct ResetBusy;
            impl Drop for ResetBusy {
                fn drop(&mut self) {
                    CAM_ACTION_BUSY.store(false, Ordering::Release);
                }
            }
            let _reset = ResetBusy;
            if !ensure_camera_open_and_mode(true) {
                audio_cue(300, 140);
                return;
            }
            if norm_tap(0.500, 0.835) {
                // Sync the red recording dot to the exact moment iOS actually starts recording!
                NATIVE_CAM_RECORDING.store(true, Ordering::Release);
                audio_cue(880, 65);
                audio_cue(1320, 75);
                tracing::info!("vphone_camera: started real GTA VI Camera video -> iOS 27 Photos.app");
            } else {
                audio_cue(300, 140);
            }
        });
    } else {
        // Keep streaming fresh frames briefly while AVAssetWriter finalizes the .MOV
        NATIVE_PHOTO_BOOST_UNTIL_MS.store(epoch_ms() + 3000, Ordering::Release);
        std::thread::spawn(|| {
            struct ResetBusy;
            impl Drop for ResetBusy {
                fn drop(&mut self) {
                    CAM_ACTION_BUSY.store(false, Ordering::Release);
                }
            }
            let _reset = ResetBusy;
            let _ = norm_tap(0.500, 0.835);
            // Sync the red recording dot OFF at the exact moment iOS stops recording!
            NATIVE_CAM_RECORDING.store(false, Ordering::Release);
            audio_cue(1320, 65);
            audio_cue(880, 90);
            tracing::info!("vphone_camera: stopped real GTA VI Camera video -> saved to iOS 27 Photos.app Camera Roll");
        });
    }
}

use windows::Win32::Graphics::Direct3D::Fxc::D3DCompile;
use windows::Win32::Graphics::Direct3D::{D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST, ID3DBlob};
use windows::Win32::Graphics::Direct3D12::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::Win32::Foundation::RECT;
use windows::core::{PCSTR, s};

use super::transition;

const CAM_W: u32 = 1280;
const CAM_H: u32 = 720;
const CAM_BPR: u32 = CAM_W * 4;
const CAM_BYTES: usize = (CAM_BPR * CAM_H) as usize; // 3,686,400 bytes (exact CamFixMovieRecording 1280x720)
const READBACK_SLOTS: usize = 3;
const CAPTURE_INTERVAL_ACTIVE: Duration = Duration::from_millis(66); // ~15 FPS during F11 recording / F9 boost
const CAPTURE_INTERVAL_IDLE: Duration = Duration::from_millis(125); // ~8 FPS while idle (3x less QEMU vsock CPU!)

const CAM_CAPTURE_HLSL: &str = r#"
cbuffer CamParams : register(b0) {
    float u0;
    float v0;
    float u_span;
    float v_span;
    float is_hdr;
    float is_linear_srgb;
    float flip_x;
    float _p3;
};
Texture2D<float4> src_tex : register(t0);
RWByteAddressBuffer dst_bgra : register(u0);
SamplerState samp : register(s0);

[numthreads(16, 16, 1)]
void cs(uint3 dtid : SV_DispatchThreadID) {
    if (dtid.x >= 1280u || dtid.y >= 720u) return;
    float u_norm = (float(dtid.x) + 0.5) / 1280.0;
    if (flip_x > 0.5) {
        u_norm = 1.0 - u_norm;
    }
    float2 uv = float2(
        u0 + u_norm * u_span,
        v0 + ((float(dtid.y) + 0.5) / 720.0) * v_span
    );
    float3 c = src_tex.SampleLevel(samp, uv, 0).rgb;
    if (is_hdr > 0.5) {
        c = max(c, 0.0);
        c = c / (1.0 + c);
        c = pow(c, 1.0 / 2.2);
    } else if (is_linear_srgb > 0.5) {
        c = pow(saturate(c), 1.0 / 2.2);
    }
    uint3 rgb = (uint3)round(saturate(c) * 255.0);
    // Little-endian 32-bit BGRA: byte0=B, byte1=G, byte2=R, byte3=A
    uint bgra = (255u << 24) | (rgb.r << 16) | (rgb.g << 8) | rgb.b;
    dst_bgra.Store((dtid.y * 1280u + dtid.x) * 4u, bgra);
}
"#;

struct StreamerMailbox {
    frame: Vec<u8>,
    seq: u64,
    shutdown: bool,
}

struct StreamerHandle {
    state: Arc<(Mutex<StreamerMailbox>, Condvar)>,
}

impl StreamerHandle {
    fn spawn() -> Self {
        let state = Arc::new((
            Mutex::new(StreamerMailbox {
                frame: vec![0u8; CAM_BYTES],
                seq: 0,
                shutdown: false,
            }),
            Condvar::new(),
        ));
        let worker_state = Arc::clone(&state);
        let _ = std::thread::Builder::new()
            .name("vphone-camera-stream".to_string())
            .spawn(move || streamer_loop(worker_state));
        Self { state }
    }

    fn publish(&self, bytes: &[u8]) {
        if bytes.len() != CAM_BYTES {
            return;
        }
        let (lock, cv) = &*self.state;
        if let Ok(mut guard) = lock.try_lock() {
            guard.frame.copy_from_slice(bytes);
            guard.seq = guard.seq.wrapping_add(1);
            cv.notify_one();
        }
    }
}

impl Drop for StreamerHandle {
    fn drop(&mut self) {
        let (lock, cv) = &*self.state;
        if let Ok(mut guard) = lock.lock() {
            guard.shutdown = true;
            cv.notify_all();
        }
    }
}

fn connect_vsock_1338() -> Option<TcpStream> {
    let port: u16 = std::env::var("VPHONE_VSOCK_PORT")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(4456);
    let mut stream = TcpStream::connect_timeout(
        &std::net::SocketAddr::from(([127, 0, 0, 1], port)),
        Duration::from_millis(600),
    )
    .ok()?;
    let _ = stream.set_nodelay(true);
    let _ = stream.set_write_timeout(Some(Duration::from_secs(2)));
    let _ = stream.set_read_timeout(Some(Duration::from_secs(2)));
    stream.write_all(b"CONNECT 1338\n").ok()?;
    let mut line = Vec::with_capacity(32);
    let mut byte = [0u8; 1];
    while line.len() < 64 {
        if stream.read_exact(&mut byte).is_err() {
            return None;
        }
        line.push(byte[0]);
        if byte[0] == b'\n' {
            break;
        }
    }
    if line.starts_with(b"OK ") {
        tracing::info!(port, "vphone_camera: connected to iOS 27 virtual camera (vsock 1338)");
        Some(stream)
    } else {
        None
    }
}

fn send_vcam_frame(stream: &mut TcpStream, pixels: &[u8], ts_ns: u64) -> bool {
    let hdr = format!(
        "{{\"w\":{},\"h\":{},\"bpr\":{},\"fmt\":1111970369,\"ts\":{},\"cams\":[0,1]}}",
        CAM_W, CAM_H, CAM_BPR, ts_ns
    );
    let hdr_bytes = hdr.as_bytes();
    let total_len = (4 + hdr_bytes.len() + pixels.len()) as u32;
    let hdr_len = hdr_bytes.len() as u32;
    let mut prefix = [0u8; 8];
    prefix[0..4].copy_from_slice(&total_len.to_le_bytes());
    prefix[4..8].copy_from_slice(&hdr_len.to_le_bytes());
    stream.write_all(&prefix).is_ok()
        && stream.write_all(hdr_bytes).is_ok()
        && stream.write_all(pixels).is_ok()
}

fn streamer_loop(state: Arc<(Mutex<StreamerMailbox>, Condvar)>) {
    let mut local = vec![0u8; CAM_BYTES];
    let mut last_seq = 0u64;
    let mut conn: Option<TcpStream> = None;
    let mut last_attempt = Instant::now() - Duration::from_secs(10);

    loop {
        {
            let (lock, cv) = &*state;
            let mut guard = match lock.lock() {
                Ok(g) => g,
                Err(_) => return,
            };
            while !guard.shutdown && guard.seq == last_seq {
                guard = match cv.wait(guard) {
                    Ok(g) => g,
                    Err(_) => return,
                };
            }
            if guard.shutdown {
                return;
            }
            local.copy_from_slice(&guard.frame);
            last_seq = guard.seq;
        }

        if conn.is_none() {
            if last_attempt.elapsed() < Duration::from_secs(1) {
                continue;
            }
            last_attempt = Instant::now();
            conn = connect_vsock_1338();
            if conn.is_none() {
                continue;
            }
        }

        let ts_ns = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos() as u64)
            .unwrap_or(0);

        if let Some(stream) = conn.as_mut() {
            // Single clean frame per tick into vphone-vcam-frame.shm (zero alternating flip!)
            if !send_vcam_frame(stream, &local, ts_ns) {
                tracing::info!("vphone_camera: vsock 1338 disconnected; will reconnect");
                conn = None;
            }
        }
    }
}

struct GpuCamResources {
    root: ID3D12RootSignature,
    pso: ID3D12PipelineState,
    srv_heap: ID3D12DescriptorHeap,
    uav_buf: ID3D12Resource,
    readback: [ID3D12Resource; READBACK_SLOTS],
    readback_ptr: [*const u8; READBACK_SLOTS],
    slot: usize,
    filled_slots: usize,
}

// SAFETY: only accessed under Presenter mutex on the present thread.
unsafe impl Send for GpuCamResources {}

impl GpuCamResources {
    fn new(device: &ID3D12Device) -> Option<Self> {
        let mut cs_blob: Option<ID3DBlob> = None;
        let mut err_blob: Option<ID3DBlob> = None;
        let hr = unsafe {
            D3DCompile(
                CAM_CAPTURE_HLSL.as_ptr().cast(),
                CAM_CAPTURE_HLSL.len(),
                PCSTR::null(),
                None,
                None,
                s!("cs"),
                s!("cs_5_0"),
                0,
                0,
                &mut cs_blob,
                Some(&mut err_blob),
            )
        };
        if hr.is_err() {
            if let Some(err) = err_blob {
                let msg = unsafe {
                    std::slice::from_raw_parts(
                        err.GetBufferPointer().cast::<u8>(),
                        err.GetBufferSize(),
                    )
                };
                tracing::warn!(
                    err = %String::from_utf8_lossy(msg),
                    "vphone_camera: HLSL compile failed"
                );
            }
            return None;
        }
        let cs = cs_blob?;

        let range = D3D12_DESCRIPTOR_RANGE1 {
            RangeType: D3D12_DESCRIPTOR_RANGE_TYPE_SRV,
            NumDescriptors: 1,
            BaseShaderRegister: 0,
            RegisterSpace: 0,
            Flags: D3D12_DESCRIPTOR_RANGE_FLAG_DATA_VOLATILE,
            OffsetInDescriptorsFromTableStart: 0,
        };
        let params = [
            D3D12_ROOT_PARAMETER1 {
                ParameterType: D3D12_ROOT_PARAMETER_TYPE_32BIT_CONSTANTS,
                Anonymous: D3D12_ROOT_PARAMETER1_0 {
                    Constants: D3D12_ROOT_CONSTANTS {
                        ShaderRegister: 0,
                        RegisterSpace: 0,
                        Num32BitValues: 8,
                    },
                },
                ShaderVisibility: D3D12_SHADER_VISIBILITY_ALL,
            },
            D3D12_ROOT_PARAMETER1 {
                ParameterType: D3D12_ROOT_PARAMETER_TYPE_DESCRIPTOR_TABLE,
                Anonymous: D3D12_ROOT_PARAMETER1_0 {
                    DescriptorTable: D3D12_ROOT_DESCRIPTOR_TABLE1 {
                        NumDescriptorRanges: 1,
                        pDescriptorRanges: &range,
                    },
                },
                ShaderVisibility: D3D12_SHADER_VISIBILITY_ALL,
            },
            D3D12_ROOT_PARAMETER1 {
                ParameterType: D3D12_ROOT_PARAMETER_TYPE_UAV,
                Anonymous: D3D12_ROOT_PARAMETER1_0 {
                    Descriptor: D3D12_ROOT_DESCRIPTOR1 {
                        ShaderRegister: 0,
                        RegisterSpace: 0,
                        Flags: D3D12_ROOT_DESCRIPTOR_FLAG_DATA_VOLATILE,
                    },
                },
                ShaderVisibility: D3D12_SHADER_VISIBILITY_ALL,
            },
        ];
        let sampler = D3D12_STATIC_SAMPLER_DESC {
            Filter: D3D12_FILTER_MIN_MAG_MIP_LINEAR,
            AddressU: D3D12_TEXTURE_ADDRESS_MODE_CLAMP,
            AddressV: D3D12_TEXTURE_ADDRESS_MODE_CLAMP,
            AddressW: D3D12_TEXTURE_ADDRESS_MODE_CLAMP,
            MaxAnisotropy: 1,
            ComparisonFunc: D3D12_COMPARISON_FUNC_NEVER,
            BorderColor: D3D12_STATIC_BORDER_COLOR_TRANSPARENT_BLACK,
            MaxLOD: D3D12_FLOAT32_MAX,
            ShaderRegister: 0,
            RegisterSpace: 0,
            ShaderVisibility: D3D12_SHADER_VISIBILITY_ALL,
            ..Default::default()
        };
        let rs_desc = D3D12_VERSIONED_ROOT_SIGNATURE_DESC {
            Version: D3D_ROOT_SIGNATURE_VERSION_1_1,
            Anonymous: D3D12_VERSIONED_ROOT_SIGNATURE_DESC_0 {
                Desc_1_1: D3D12_ROOT_SIGNATURE_DESC1 {
                    NumParameters: params.len() as u32,
                    pParameters: params.as_ptr(),
                    NumStaticSamplers: 1,
                    pStaticSamplers: &sampler,
                    Flags: D3D12_ROOT_SIGNATURE_FLAG_NONE,
                },
            },
        };

        unsafe {
            let mut blob: Option<ID3DBlob> = None;
            let mut rs_err: Option<ID3DBlob> = None;
            D3D12SerializeVersionedRootSignature(&rs_desc, &mut blob, Some(&mut rs_err)).ok()?;
            let blob = blob?;
            let bytes = std::slice::from_raw_parts(
                blob.GetBufferPointer().cast::<u8>(),
                blob.GetBufferSize(),
            );
            let root = device.CreateRootSignature::<ID3D12RootSignature>(0, bytes).ok()?;

            let pso_desc = D3D12_COMPUTE_PIPELINE_STATE_DESC {
                pRootSignature: std::mem::transmute_copy(&root),
                CS: D3D12_SHADER_BYTECODE {
                    pShaderBytecode: cs.GetBufferPointer(),
                    BytecodeLength: cs.GetBufferSize(),
                },
                ..Default::default()
            };
            let pso = device.CreateComputePipelineState(&pso_desc).ok()?;

            let heap_desc = D3D12_DESCRIPTOR_HEAP_DESC {
                Type: D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV,
                NumDescriptors: 1,
                Flags: D3D12_DESCRIPTOR_HEAP_FLAG_SHADER_VISIBLE,
                NodeMask: 0,
            };
            let srv_heap = device.CreateDescriptorHeap(&heap_desc).ok()?;

            let def_heap = D3D12_HEAP_PROPERTIES {
                Type: D3D12_HEAP_TYPE_DEFAULT,
                ..Default::default()
            };
            let uav_desc = D3D12_RESOURCE_DESC {
                Dimension: D3D12_RESOURCE_DIMENSION_BUFFER,
                Width: CAM_BYTES as u64,
                Height: 1,
                DepthOrArraySize: 1,
                MipLevels: 1,
                Format: DXGI_FORMAT_UNKNOWN,
                SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                Layout: D3D12_TEXTURE_LAYOUT_ROW_MAJOR,
                Flags: D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS,
                ..Default::default()
            };
            let mut uav_buf: Option<ID3D12Resource> = None;
            device
                .CreateCommittedResource(
                    &def_heap,
                    D3D12_HEAP_FLAG_NONE,
                    &uav_desc,
                    D3D12_RESOURCE_STATE_COMMON,
                    None,
                    &mut uav_buf,
                )
                .ok()?;
            let uav_buf = uav_buf?;

            let rb_heap = D3D12_HEAP_PROPERTIES {
                Type: D3D12_HEAP_TYPE_READBACK,
                ..Default::default()
            };
            let rb_desc = D3D12_RESOURCE_DESC {
                Dimension: D3D12_RESOURCE_DIMENSION_BUFFER,
                Width: CAM_BYTES as u64,
                Height: 1,
                DepthOrArraySize: 1,
                MipLevels: 1,
                Format: DXGI_FORMAT_UNKNOWN,
                SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                Layout: D3D12_TEXTURE_LAYOUT_ROW_MAJOR,
                Flags: D3D12_RESOURCE_FLAG_NONE,
                ..Default::default()
            };
            let mut readbacks: Vec<ID3D12Resource> = Vec::with_capacity(READBACK_SLOTS);
            let mut ptrs = [std::ptr::null::<u8>(); READBACK_SLOTS];
            for i in 0..READBACK_SLOTS {
                let mut rb: Option<ID3D12Resource> = None;
                device
                    .CreateCommittedResource(
                        &rb_heap,
                        D3D12_HEAP_FLAG_NONE,
                        &rb_desc,
                        D3D12_RESOURCE_STATE_COPY_DEST,
                        None,
                        &mut rb,
                    )
                    .ok()?;
                let rb = rb?;
                let mut mapped: *mut std::ffi::c_void = std::ptr::null_mut();
                rb.Map(0, None, Some(&mut mapped)).ok()?;
                ptrs[i] = mapped.cast::<u8>();
                readbacks.push(rb);
            }
            let readback: [ID3D12Resource; READBACK_SLOTS] = readbacks.try_into().ok()?;

            tracing::info!("vphone_camera: D3D12 1280x720 compute capture pipeline ready");
            Some(Self {
                root,
                pso,
                srv_heap,
                uav_buf,
                readback,
                readback_ptr: ptrs,
                slot: 0,
                filled_slots: 0,
            })
        }
    }
}

const CAM_HUD_HLSL: &str = r#"
cbuffer HudParams : register(b0) {
    float width;
    float height;
    float flash_alpha;
    float rec_pulse;
};
struct V {
    float4 pos : SV_Position;
    float2 uv  : TEXCOORD0;
};
V vs(uint id : SV_VertexID) {
    V o;
    float2 uv = float2((id << 1) & 2, id & 2);
    o.uv = uv;
    o.pos = float4(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0, 0.0, 1.0);
    return o;
}
float4 ps(V v) : SV_Target {
    float4 outc = float4(1.0, 1.0, 1.0, flash_alpha);
    if (rec_pulse > 0.01) {
        float2 px = v.uv * float2(width, height);
        float2 center = float2(width - 44.0, 44.0);
        float d = length(px - center);
        // Dark translucent ring + pulsing bright red recording circle
        if (d < 20.0) {
            float ring_a = smoothstep(20.0, 18.0, d) * 0.65;
            float4 ring = float4(0.05, 0.05, 0.05, ring_a);
            float dot_a = smoothstep(13.0, 11.2, d) * rec_pulse;
            float4 dotc = float4(0.95, 0.10, 0.10, dot_a);
            float4 badge = lerp(ring, float4(dotc.rgb, 1.0), dot_a);
            badge.a = max(ring.a, dot_a);
            outc = lerp(badge, float4(1.0, 1.0, 1.0, 1.0), flash_alpha);
            outc.a = max(badge.a, flash_alpha);
        }
    }
    if (outc.a <= 0.002) {
        discard;
    }
    return outc;
}
"#;

struct HudOverlayGpu {
    root: ID3D12RootSignature,
    pso: ID3D12PipelineState,
    rtv_heap: ID3D12DescriptorHeap,
    format: DXGI_FORMAT,
}

unsafe impl Send for HudOverlayGpu {}

impl HudOverlayGpu {
    fn new(device: &ID3D12Device, format: DXGI_FORMAT) -> Option<Self> {
        let mut vs_blob: Option<ID3DBlob> = None;
        let mut ps_blob: Option<ID3DBlob> = None;
        unsafe {
            D3DCompile(
                CAM_HUD_HLSL.as_ptr().cast(),
                CAM_HUD_HLSL.len(),
                PCSTR::null(),
                None,
                None,
                s!("vs"),
                s!("vs_5_0"),
                0,
                0,
                &mut vs_blob,
                None,
            )
            .ok()?;
            D3DCompile(
                CAM_HUD_HLSL.as_ptr().cast(),
                CAM_HUD_HLSL.len(),
                PCSTR::null(),
                None,
                None,
                s!("ps"),
                s!("ps_5_0"),
                0,
                0,
                &mut ps_blob,
                None,
            )
            .ok()?;
        }
        let vs = vs_blob?;
        let ps = ps_blob?;
        let param = D3D12_ROOT_PARAMETER1 {
            ParameterType: D3D12_ROOT_PARAMETER_TYPE_32BIT_CONSTANTS,
            Anonymous: D3D12_ROOT_PARAMETER1_0 {
                Constants: D3D12_ROOT_CONSTANTS {
                    ShaderRegister: 0,
                    RegisterSpace: 0,
                    Num32BitValues: 4,
                },
            },
            ShaderVisibility: D3D12_SHADER_VISIBILITY_PIXEL,
        };
        let rs_desc = D3D12_VERSIONED_ROOT_SIGNATURE_DESC {
            Version: D3D_ROOT_SIGNATURE_VERSION_1_1,
            Anonymous: D3D12_VERSIONED_ROOT_SIGNATURE_DESC_0 {
                Desc_1_1: D3D12_ROOT_SIGNATURE_DESC1 {
                    NumParameters: 1,
                    pParameters: &param,
                    NumStaticSamplers: 0,
                    pStaticSamplers: std::ptr::null(),
                    Flags: D3D12_ROOT_SIGNATURE_FLAG_NONE,
                },
            },
        };
        unsafe {
            let mut blob: Option<ID3DBlob> = None;
            D3D12SerializeVersionedRootSignature(&rs_desc, &mut blob, None).ok()?;
            let blob = blob?;
            let bytes = std::slice::from_raw_parts(
                blob.GetBufferPointer().cast::<u8>(),
                blob.GetBufferSize(),
            );
            let root = device.CreateRootSignature::<ID3D12RootSignature>(0, bytes).ok()?;

            let mut blend = D3D12_BLEND_DESC::default();
            blend.RenderTarget[0] = D3D12_RENDER_TARGET_BLEND_DESC {
                BlendEnable: true.into(),
                SrcBlend: D3D12_BLEND_SRC_ALPHA,
                DestBlend: D3D12_BLEND_INV_SRC_ALPHA,
                BlendOp: D3D12_BLEND_OP_ADD,
                SrcBlendAlpha: D3D12_BLEND_ONE,
                DestBlendAlpha: D3D12_BLEND_INV_SRC_ALPHA,
                BlendOpAlpha: D3D12_BLEND_OP_ADD,
                RenderTargetWriteMask: D3D12_COLOR_WRITE_ENABLE_ALL.0 as u8,
                ..Default::default()
            };
            let mut rtv_formats = [DXGI_FORMAT_UNKNOWN; 8];
            rtv_formats[0] = format;
            let pso_desc = D3D12_GRAPHICS_PIPELINE_STATE_DESC {
                pRootSignature: std::mem::transmute_copy(&root),
                VS: D3D12_SHADER_BYTECODE {
                    pShaderBytecode: vs.GetBufferPointer(),
                    BytecodeLength: vs.GetBufferSize(),
                },
                PS: D3D12_SHADER_BYTECODE {
                    pShaderBytecode: ps.GetBufferPointer(),
                    BytecodeLength: ps.GetBufferSize(),
                },
                BlendState: blend,
                SampleMask: u32::MAX,
                RasterizerState: D3D12_RASTERIZER_DESC {
                    FillMode: D3D12_FILL_MODE_SOLID,
                    CullMode: D3D12_CULL_MODE_NONE,
                    ..Default::default()
                },
                PrimitiveTopologyType: D3D12_PRIMITIVE_TOPOLOGY_TYPE_TRIANGLE,
                NumRenderTargets: 1,
                RTVFormats: rtv_formats,
                SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                ..Default::default()
            };
            let pso = device.CreateGraphicsPipelineState(&pso_desc).ok()?;
            let rtv_heap = device
                .CreateDescriptorHeap(&D3D12_DESCRIPTOR_HEAP_DESC {
                    Type: D3D12_DESCRIPTOR_HEAP_TYPE_RTV,
                    NumDescriptors: 1,
                    Flags: D3D12_DESCRIPTOR_HEAP_FLAG_NONE,
                    NodeMask: 0,
                })
                .ok()?;
            Some(Self { root, pso, rtv_heap, format })
        }
    }
}

pub(crate) struct VPhoneCameraCapture {
    gpu: Option<GpuCamResources>,
    gpu_init_tried: bool,
    hud: Option<HudOverlayGpu>,
    streamer: Option<StreamerHandle>,
    last_capture: Instant,
}

impl VPhoneCameraCapture {
    pub(crate) fn new() -> Self {
        Self {
            gpu: None,
            gpu_init_tried: false,
            hud: None,
            streamer: None,
            last_capture: Instant::now() - Duration::from_secs(1),
        }
    }

    /// True while the F9 white shutter flash OR F11 pulsing red recording circle should be drawn.
    pub(crate) fn wants_hud_overlay(&self) -> bool {
        NATIVE_CAM_RECORDING.load(Ordering::Relaxed)
            || epoch_ms() < FLASH_UNTIL_MS.load(Ordering::Relaxed)
    }

    /// Draws the white F9 camera flash and/or top-right pulsing red F11 recording dot onto `back`
    /// (which must already be in `D3D12_RESOURCE_STATE_RENDER_TARGET`).
    pub(crate) fn record_hud_overlay(
        &mut self,
        device: &ID3D12Device,
        list: &ID3D12GraphicsCommandList,
        back: &ID3D12Resource,
        format: DXGI_FORMAT,
        width: u32,
        height: u32,
    ) {
        if self.hud.as_ref().is_none_or(|h| h.format != format) {
            self.hud = HudOverlayGpu::new(device, format);
        }
        let Some(hud) = self.hud.as_ref() else {
            return;
        };
        let now = epoch_ms();
        let flash_until = FLASH_UNTIL_MS.load(Ordering::Relaxed);
        let flash_alpha = if now < flash_until {
            let rem = (flash_until - now).min(200) as f32 / 200.0;
            rem * rem * 0.78
        } else {
            0.0
        };
        let rec_pulse = if NATIVE_CAM_RECORDING.load(Ordering::Relaxed) {
            let t = (now % 1000) as f32 / 1000.0;
            0.55 + 0.45 * (t * std::f32::consts::TAU).sin()
        } else {
            0.0
        };
        let constants: [u32; 4] = [
            (width as f32).to_bits(),
            (height as f32).to_bits(),
            flash_alpha.to_bits(),
            rec_pulse.to_bits(),
        ];
        let vp = D3D12_VIEWPORT {
            TopLeftX: 0.0,
            TopLeftY: 0.0,
            Width: width as f32,
            Height: height as f32,
            MinDepth: 0.0,
            MaxDepth: 1.0,
        };
        let sc = RECT {
            left: 0,
            top: 0,
            right: width as i32,
            bottom: height as i32,
        };
        unsafe {
            let rtv = hud.rtv_heap.GetCPUDescriptorHandleForHeapStart();
            device.CreateRenderTargetView(back, None, rtv);
            list.OMSetRenderTargets(1, Some(&rtv), false, None);
            list.RSSetViewports(&[vp]);
            list.RSSetScissorRects(&[sc]);
            list.SetGraphicsRootSignature(&hud.root);
            list.SetPipelineState(&hud.pso);
            list.SetGraphicsRoot32BitConstants(0, 4, constants.as_ptr().cast(), 0);
            list.IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
            list.DrawInstanced(3, 1, 0, 0);
        }
    }

    /// Returns true when Pocket-iOS OR GTA VI's real native Camera bridge needs a frame.
    /// Uses 15 FPS when actively recording/snapping and 8 FPS when idle so QEMU iOS 27 stays snappy!
    pub(crate) fn wants_capture(&self, vphone_active: bool, native_phone_up: bool) -> bool {
        let boost = epoch_ms() < NATIVE_PHOTO_BOOST_UNTIL_MS.load(Ordering::Relaxed);
        let recording = NATIVE_CAM_RECORDING.load(Ordering::Relaxed);
        let needed = vphone_active || native_phone_up || recording || boost;
        let interval = if recording || boost {
            CAPTURE_INTERVAL_ACTIVE
        } else {
            CAPTURE_INTERVAL_IDLE
        };
        needed && self.last_capture.elapsed() >= interval
    }

    /// Records the D3D12 compute downsample + async readback onto `list`.
    /// When `fullscreen` is true (GTA VI's real native Camera app — Rear OR Front Selfie),
    /// captures the full unobstructed 16:9 GTA VI frame!
    pub(crate) fn record_capture(
        &mut self,
        device: &ID3D12Device,
        list: &ID3D12GraphicsCommandList,
        src_tex: &ID3D12Resource,
        format: DXGI_FORMAT,
        fullscreen: bool,
    ) {
        if !self.gpu_init_tried {
            self.gpu_init_tried = true;
            self.gpu = GpuCamResources::new(device);
            if self.gpu.is_some() {
                self.streamer = Some(StreamerHandle::spawn());
            }
        }
        let Some(gpu) = self.gpu.as_mut() else {
            return;
        };
        self.last_capture = Instant::now();

        // Read back the oldest completed slot (submitted >= 2 ticks / ~84ms ago).
        if gpu.filled_slots >= READBACK_SLOTS {
            let ptr = gpu.readback_ptr[gpu.slot];
            if !ptr.is_null() {
                let bytes = unsafe { std::slice::from_raw_parts(ptr, CAM_BYTES) };
                if let Some(streamer) = &self.streamer {
                    streamer.publish(bytes);
                }
            }
        }

        // Update SRV for src_tex in our 1-slot shader-visible heap.
        let srv_desc = D3D12_SHADER_RESOURCE_VIEW_DESC {
            Format: format,
            ViewDimension: D3D12_SRV_DIMENSION_TEXTURE2D,
            Shader4ComponentMapping: D3D12_DEFAULT_SHADER_4_COMPONENT_MAPPING,
            Anonymous: D3D12_SHADER_RESOURCE_VIEW_DESC_0 {
                Texture2D: D3D12_TEX2D_SRV {
                    MostDetailedMip: 0,
                    MipLevels: 1,
                    PlaneSlice: 0,
                    ResourceMinLODClamp: 0.0,
                },
            },
        };

        let is_hdr = if format == DXGI_FORMAT_R16G16B16A16_FLOAT { 1.0f32 } else { 0.0f32 };
        let is_linear_srgb = if format == DXGI_FORMAT_R8G8B8A8_UNORM_SRGB
            || format == DXGI_FORMAT_B8G8R8A8_UNORM_SRGB
        {
            1.0f32
        } else {
            0.0f32
        };
        let (u0, v0, u_span, v_span, flip_x) = if fullscreen {
            // GTA VI's REAL native Camera app (Rear OR Front Selfie):
            // Clean 1280x720 crop 100% INSIDE GTA VI's inner viewfinder (u in [0.22, 0.78], v in [0.06, 0.62]):
            // - Exact 16:9 (u_span == v_span == 0.56) -> zero stretching, 1:1 square pixels
            // - Zero blurred left/right pillarbars and zero GTA VI button prompts
            // - Exact 1280x720 required by iOS 27 CamFixMovieRecording.m for Photos.app .MOV videos!
            (0.22f32, 0.06f32, 0.56f32, 0.56f32, 0.0f32)
        } else {
            // Pocket-iOS live 3D in-hand viewfinder: clean 16:9 crop left of the 3D phone
            (0.00f32, 0.24f32, 0.44f32, 0.44f32, 0.0f32)
        };
        let constants: [u32; 8] = [
            u0.to_bits(),
            v0.to_bits(),
            u_span.to_bits(),
            v_span.to_bits(),
            is_hdr.to_bits(),
            is_linear_srgb.to_bits(),
            flip_x.to_bits(),
            0,
        ];

        unsafe {
            let cpu_handle = gpu.srv_heap.GetCPUDescriptorHandleForHeapStart();
            device.CreateShaderResourceView(src_tex, Some(&srv_desc), cpu_handle);

            list.ResourceBarrier(&[transition(
                &gpu.uav_buf,
                D3D12_RESOURCE_STATE_COMMON,
                D3D12_RESOURCE_STATE_UNORDERED_ACCESS,
            )]);

            list.SetDescriptorHeaps(&[Some(gpu.srv_heap.clone())]);
            list.SetComputeRootSignature(&gpu.root);
            list.SetPipelineState(&gpu.pso);
            list.SetComputeRoot32BitConstants(0, 8, constants.as_ptr().cast(), 0);
            list.SetComputeRootDescriptorTable(1, gpu.srv_heap.GetGPUDescriptorHandleForHeapStart());
            list.SetComputeRootUnorderedAccessView(2, gpu.uav_buf.GetGPUVirtualAddress());
            list.Dispatch(CAM_W.div_ceil(16), CAM_H.div_ceil(16), 1);

            list.ResourceBarrier(&[transition(
                &gpu.uav_buf,
                D3D12_RESOURCE_STATE_UNORDERED_ACCESS,
                D3D12_RESOURCE_STATE_COPY_SOURCE,
            )]);
            list.CopyResource(&gpu.readback[gpu.slot], &gpu.uav_buf);
            list.ResourceBarrier(&[transition(
                &gpu.uav_buf,
                D3D12_RESOURCE_STATE_COPY_SOURCE,
                D3D12_RESOURCE_STATE_COMMON,
            )]);
        }

        gpu.slot = (gpu.slot + 1) % READBACK_SLOTS;
        if gpu.filled_slots < READBACK_SLOTS {
            gpu.filled_slots += 1;
        }
    }
}
