// SPDX-License-Identifier: GPL-3.0-or-later
// Pocket-iOS change for LarpCity (larpcity/larp, GPL-3.0-or-later). See LICENSING.md.
//! Real 3D GTA VI Smartphone Screen RT Controller, GPU Ring Detector & Mid-Frame Injector.
//!
//! Renders **exclusively** onto GTA VI's real 3D in-hand smartphone render target
//! (`512x1024 DXGI_FORMAT_R8G8B8A8_UNORM_SRGB`) — ZERO fake 2D bezel overlay,
//! ZERO floating launcher banners!
//!
//! Native Home-Screen Hover & Launch Flow (Zero F6 needed!):
//! 1. Pull up GTA VI's real 3D smartphone (`D-Pad Up` / `Up Arrow` / `B`).
//! 2. Our GPU 16-thread compute shader reads GTA VI's untouched `512x1024` Scaleform RT
//!    (`src_copy`) and detects which native 4x4 app cell (`0..=13`) currently holds GTA VI's
//!    white selection ring (via a 4-slot zero-stall async readback ring -> `PHONE_LIVE_GRID_CELL`).
//! 3. At 125 Hz inside `victory-hle::modules::gameinput`, whenever the user navigates onto
//!    our custom **Vice Play** app icon at Row 3 Col 2 (pushing **Right** from Settings `(3,1)`,
//!    or **Down** from Weather `(2,2)` / Home `(2,3)` via Left Stick, D-Pad, WASD, or Arrows):
//!    - Input is intercepted BEFORE GTA VI sees it (so GTA VI never wraps or opens Settings).
//!    - Our `HomeComposite` pixel shader erases GTA VI's live native white ring, draws the
//!      matching white selection ring around **Vice Play**, and updates the bottom pill to
//!      `"VICE PLAY"`.
//! 4. Pressing **`A` / `Enter` / `Space`** while hovering **Vice Play** opens the **Vice Play
//!    Game Selector Screen** (Geometry Dash & Flappy Bird) directly on the real 3D phone glass!
//!    Pressing **`B` / `Backspace` / `Esc`** returns cleanly to the 4x4 Home Screen with
//!    **Vice Play** still hovered, and pressing **`B`** again pockets the phone naturally.

use std::sync::atomic::Ordering;
use std::sync::{Mutex, OnceLock};
use std::time::Instant;

use victory_phone::{GameInput, PhoneOs};
use windows::Win32::Graphics::Direct3D::Fxc::D3DCompile;
use windows::Win32::Graphics::Direct3D::{D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST, ID3DBlob};
use windows::Win32::Graphics::Direct3D12::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId};
use windows::core::{PCSTR, s};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, VK_BACK, VK_DOWN, VK_ESCAPE, VK_F6, VK_LEFT, VK_RETURN, VK_RIGHT, VK_SPACE,
    VK_UP,
};
use windows_sys::Win32::UI::Input::XboxController::{
    XINPUT_GAMEPAD_A, XINPUT_GAMEPAD_B, XINPUT_GAMEPAD_DPAD_DOWN, XINPUT_GAMEPAD_DPAD_LEFT,
    XINPUT_GAMEPAD_DPAD_RIGHT, XINPUT_GAMEPAD_DPAD_UP, XINPUT_GAMEPAD_LEFT_SHOULDER,
    XINPUT_GAMEPAD_START, XINPUT_GAMEPAD_X, XINPUT_GAMEPAD_Y, XINPUT_STATE, XInputGetState,
};

use super::{Host, HostList, transition};

const PHONE_W: u32 = 512;
const PHONE_H: u32 = 1024;
const PHONE_PITCH: u32 = PHONE_W * 4; // 2048 (exact 256-byte D3D12 row pitch multiple)
const UPLOAD_SLOTS: usize = 12;
const READBACK_SLOTS: usize = 4;
const DETECT_RESULT_BYTES: u64 = 16; // 4 x u32: [best_cell, best_score_bits, second_bits, home_ok]

const GRID_COL_X: [f32; 4] = [99.5, 203.7, 307.9, 412.1];
const GRID_ROW_Y: [f32; 4] = [373.0, 490.5, 608.0, 725.5];

/// Native cell indices (`row * 4 + col`):
///   Row 2 Col 2 = 10 (Weather)
///   Row 2 Col 3 = 11 (Home)
///   Row 3 Col 1 = 13 (Settings / Paramètres)
const CELL_WEATHER: u8 = 10;
const CELL_HOME_APP: u8 = 11;
const CELL_SETTINGS: u8 = 13;
const CELL_HOME_NO_RING: u8 = 0xFE;
const CELL_NONE: u8 = 0xFF;

const HOME_COMPOSITE_HLSL: &str = r#"
cbuffer Params : register(b0) {
    float focused;
    float hide_cx;
    float hide_cy;
    float duo; // iPhone Duo (Night Sky) frame active
};
Texture2D<float4> src_rt  : register(t0);
Texture2D<float4> overlay : register(t1);
SamplerState samp         : register(s0);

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
    // Language-, wallpaper-, and weather/time-of-day-independent 2-icon signature of GTA VI's 4x4 home screen:
    //   (0,3) Green Phone  at (432, 353)
    //   (2,1) Red News     at (204, 577)
    // (Weather at (2,2) changes color at sunset/night/cloudy, so we never gate on it!)
    // Both SRVs are UNORM_SRGB so sampled values are linear RGB.
    float3 p_green = src_rt.SampleLevel(samp, float2(432.0 / 512.0, 353.0 / 1024.0), 0).rgb;
    float3 p_red   = src_rt.SampleLevel(samp, float2(204.0 / 512.0, 577.0 / 1024.0), 0).rgb;

    bool is_green = (p_green.g > p_green.r * 1.4 + 0.02) && (p_green.g > p_green.b * 1.15);
    bool is_red   = (p_red.r   > p_red.g   * 1.7 + 0.04) && (p_red.r   > p_red.b   * 1.7 + 0.04);

    if (!(is_green && is_red)) {
        discard;
        return float4(0.0, 0.0, 0.0, 0.0);
    }

    float4 ov = overlay.SampleLevel(samp, v.uv, 0);
    if (ov.a > 0.002) {
        return ov;
    }

    // iPhone Duo (Night Sky black): paint the Duo's thick front frame into
    // the glass edges so the native home screen sits inside the Duo front
    // (the host suppresses GTA VI's own silver phone body mesh in Duo mode).
    if (duo > 0.5) {
        float2 px2 = v.uv * float2(512.0, 1024.0);
        if (px2.x < 18.0 || px2.x > 494.0 || px2.y < 38.0 || px2.y > 986.0) {
            // Night Sky frame rgb(22,24,30) in linear (RT is sRGB).
            float3 night_sky = float3(0.0060, 0.0070, 0.0110);
            float shade = 1.0 - 0.18 * (px2.y / 1024.0);
            return float4(night_sky * shade, 1.0);
        }
    }

    // When Vice Play is highlighted, cleanly mask out GTA VI's live native white ring
    // around whichever native cell currently owns GTA VI's cursor using local wallpaper
    // sampled radially outward from that icon.
    if (focused > 0.5 && hide_cx > 1.0) {
        float2 px = v.uv * float2(512.0, 1024.0);
        float2 d = px - float2(hide_cx, hide_cy);
        float ell = length(d / float2(43.5, 48.8));
        if (ell > 0.88 && ell < 1.14) {
            float3 cur = src_rt.SampleLevel(samp, v.uv, 0).rgb;
            if (min(cur.r, min(cur.g, cur.b)) > 0.32) {
                float2 dir = normalize(d + float2(1e-4, 0.0));
                float2 bg_px = float2(hide_cx, hide_cy) + dir * float2(52.5, 58.5);
                float3 bg = src_rt.SampleLevel(samp, bg_px / float2(512.0, 1024.0), 0).rgb;
                return float4(bg, 1.0);
            }
        }
    }

    discard;
    return float4(0.0, 0.0, 0.0, 0.0);
}
"#;

const DETECT_CELL_HLSL: &str = r#"
Texture2D<float4> src_rt : register(t0);
RWByteAddressBuffer out_buf : register(u0);
SamplerState samp : register(s0);

static const float COL_X[4] = { 99.5, 203.7, 307.9, 412.1 };
static const float ROW_Y[4] = { 373.0, 490.5, 608.0, 725.5 };
static const float TWO_PI = 6.28318530718;

groupshared float gs_scores[16];
groupshared uint gs_home_ok;

float min3(float3 c) {
    return min(c.r, min(c.g, c.b));
}

[numthreads(16, 1, 1)]
void cs_detect(uint tid : SV_GroupIndex) {
    if (tid == 0) {
        float3 p_green = src_rt.SampleLevel(samp, float2(432.0 / 512.0, 353.0 / 1024.0), 0).rgb;
        float3 p_red   = src_rt.SampleLevel(samp, float2(204.0 / 512.0, 577.0 / 1024.0), 0).rgb;
        bool is_green = (p_green.g > p_green.r * 1.4 + 0.02) && (p_green.g > p_green.b * 1.15);
        bool is_red   = (p_red.r   > p_red.g   * 1.7 + 0.04) && (p_red.r   > p_red.b   * 1.7 + 0.04);
        gs_home_ok = (is_green && is_red) ? 1u : 0u;
    }
    GroupMemoryBarrierWithGroupSync();

    float score = 0.0;
    if (gs_home_ok != 0u && tid < 14u) {
        uint r = tid / 4u;
        uint c = tid % 4u;
        float2 center = float2(COL_X[c], ROW_Y[r]);
        for (uint k = 0u; k < 24u; k++) {
            float a = (float(k) + 0.5) * (TWO_PI / 24.0);
            float2 dir = float2(cos(a), sin(a));
            float2 uv0 = (center + dir * float2(41.8, 46.8)) / float2(512.0, 1024.0);
            float2 uv1 = (center + dir * float2(43.5, 48.8)) / float2(512.0, 1024.0);
            float2 uv2 = (center + dir * float2(45.2, 50.8)) / float2(512.0, 1024.0);
            float2 uv_out = (center + dir * float2(52.0, 58.2)) / float2(512.0, 1024.0);

            float w0 = min3(src_rt.SampleLevel(samp, uv0, 0).rgb);
            float w1 = min3(src_rt.SampleLevel(samp, uv1, 0).rgb);
            float w2 = min3(src_rt.SampleLevel(samp, uv2, 0).rgb);
            float ring_w = max(w0, max(w1, w2));
            float bg_w = min3(src_rt.SampleLevel(samp, uv_out, 0).rgb);
            float delta = ring_w - bg_w;
            if (ring_w > 0.36 && delta > 0.08) {
                score += 1.0 + delta;
            }
        }
    }
    gs_scores[tid] = score;
    GroupMemoryBarrierWithGroupSync();

    if (tid == 0) {
        uint best_idx = 0xFFFFFFFFu;
        float best_val = 0.0;
        float second_val = 0.0;
        if (gs_home_ok != 0u) {
            for (uint i = 0u; i < 14u; i++) {
                float s = gs_scores[i];
                if (s > best_val) {
                    second_val = best_val;
                    best_val = s;
                    best_idx = i;
                } else if (s > second_val) {
                    second_val = s;
                }
            }
            if (best_val < 10.0) {
                best_idx = 0xFFFFFFFFu;
            }
        }
        out_buf.Store4(0, uint4(best_idx, asuint(best_val), asuint(second_val), gs_home_ok));
    }
}
"#;

fn compile_hlsl(source: &str, name: PCSTR, entry: PCSTR, target: PCSTR) -> Option<ID3DBlob> {
    let mut code: Option<ID3DBlob> = None;
    let mut errors: Option<ID3DBlob> = None;
    unsafe {
        if D3DCompile(
            source.as_ptr().cast(),
            source.len(),
            name,
            None,
            None,
            entry,
            target,
            0,
            0,
            &mut code,
            Some(&mut errors),
        )
        .is_err()
        {
            if let Some(err) = errors {
                let txt = std::slice::from_raw_parts(
                    err.GetBufferPointer().cast::<u8>(),
                    err.GetBufferSize(),
                );
                tracing::warn!("phone_rt shader error: {}", String::from_utf8_lossy(txt));
            }
            return None;
        }
    }
    code
}

struct HomeCompositePipe {
    root: ID3D12RootSignature,
    pso: ID3D12PipelineState,
}

unsafe impl Send for HomeCompositePipe {}

impl HomeCompositePipe {
    fn new(host: &Host) -> Option<Self> {
        let vs = compile_hlsl(HOME_COMPOSITE_HLSL, s!("phone_rt_home"), s!("vs"), s!("vs_5_1"))?;
        let ps = compile_hlsl(HOME_COMPOSITE_HLSL, s!("phone_rt_home"), s!("ps"), s!("ps_5_1"))?;
        let device = &host.device;

        let range = D3D12_DESCRIPTOR_RANGE1 {
            RangeType: D3D12_DESCRIPTOR_RANGE_TYPE_SRV,
            NumDescriptors: 2,
            BaseShaderRegister: 0,
            RegisterSpace: 0,
            Flags: D3D12_DESCRIPTOR_RANGE_FLAG_DATA_VOLATILE,
            OffsetInDescriptorsFromTableStart: D3D12_DESCRIPTOR_RANGE_OFFSET_APPEND,
        };
        let params = [
            D3D12_ROOT_PARAMETER1 {
                ParameterType: D3D12_ROOT_PARAMETER_TYPE_32BIT_CONSTANTS,
                Anonymous: D3D12_ROOT_PARAMETER1_0 {
                    Constants: D3D12_ROOT_CONSTANTS {
                        ShaderRegister: 0,
                        RegisterSpace: 0,
                        Num32BitValues: 4,
                    },
                },
                ShaderVisibility: D3D12_SHADER_VISIBILITY_PIXEL,
            },
            D3D12_ROOT_PARAMETER1 {
                ParameterType: D3D12_ROOT_PARAMETER_TYPE_DESCRIPTOR_TABLE,
                Anonymous: D3D12_ROOT_PARAMETER1_0 {
                    DescriptorTable: D3D12_ROOT_DESCRIPTOR_TABLE1 {
                        NumDescriptorRanges: 1,
                        pDescriptorRanges: &range,
                    },
                },
                ShaderVisibility: D3D12_SHADER_VISIBILITY_PIXEL,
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
            ShaderVisibility: D3D12_SHADER_VISIBILITY_PIXEL,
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
        let mut blob: Option<ID3DBlob> = None;
        let mut err: Option<ID3DBlob> = None;
        unsafe {
            D3D12SerializeVersionedRootSignature(&rs_desc, &mut blob, Some(&mut err)).ok()?;
            let blob = blob?;
            let bytes = std::slice::from_raw_parts(
                blob.GetBufferPointer().cast::<u8>(),
                blob.GetBufferSize(),
            );
            let root = device.CreateRootSignature::<ID3D12RootSignature>(0, bytes).ok()?;

            let mut pso_desc = D3D12_GRAPHICS_PIPELINE_STATE_DESC {
                pRootSignature: std::mem::transmute_copy(&root),
                VS: D3D12_SHADER_BYTECODE {
                    pShaderBytecode: vs.GetBufferPointer(),
                    BytecodeLength: vs.GetBufferSize(),
                },
                PS: D3D12_SHADER_BYTECODE {
                    pShaderBytecode: ps.GetBufferPointer(),
                    BytecodeLength: ps.GetBufferSize(),
                },
                SampleMask: u32::MAX,
                RasterizerState: D3D12_RASTERIZER_DESC {
                    FillMode: D3D12_FILL_MODE_SOLID,
                    CullMode: D3D12_CULL_MODE_NONE,
                    ..Default::default()
                },
                PrimitiveTopologyType: D3D12_PRIMITIVE_TOPOLOGY_TYPE_TRIANGLE,
                NumRenderTargets: 1,
                SampleDesc: DXGI_SAMPLE_DESC {
                    Count: 1,
                    Quality: 0,
                },
                ..Default::default()
            };
            pso_desc.RTVFormats[0] = DXGI_FORMAT_R8G8B8A8_UNORM_SRGB;
            pso_desc.BlendState.RenderTarget[0] = D3D12_RENDER_TARGET_BLEND_DESC {
                BlendEnable: true.into(),
                LogicOpEnable: false.into(),
                SrcBlend: D3D12_BLEND_SRC_ALPHA,
                DestBlend: D3D12_BLEND_INV_SRC_ALPHA,
                BlendOp: D3D12_BLEND_OP_ADD,
                SrcBlendAlpha: D3D12_BLEND_ONE,
                DestBlendAlpha: D3D12_BLEND_INV_SRC_ALPHA,
                BlendOpAlpha: D3D12_BLEND_OP_ADD,
                LogicOp: D3D12_LOGIC_OP_NOOP,
                RenderTargetWriteMask: D3D12_COLOR_WRITE_ENABLE_ALL.0 as u8,
            };
            let pso = device
                .CreateGraphicsPipelineState(&pso_desc)
                .map_err(|e| {
                    tracing::warn!(?e, "phone_rt: CreateGraphicsPipelineState failed");
                    e
                })
                .ok()?;
            Some(Self { root, pso })
        }
    }
}

struct DetectCellPass {
    root: ID3D12RootSignature,
    pso: ID3D12PipelineState,
    uav_buf: ID3D12Resource,
    uav_init: bool,
    readback_buf: ID3D12Resource,
    readback_ptr: *const u32,
    turn: u64,
}

unsafe impl Send for DetectCellPass {}

impl DetectCellPass {
    fn new(host: &Host) -> Option<Self> {
        let cs = compile_hlsl(
            DETECT_CELL_HLSL,
            s!("phone_rt_detect"),
            s!("cs_detect"),
            s!("cs_5_1"),
        )?;
        let device = &host.device;

        let range = D3D12_DESCRIPTOR_RANGE1 {
            RangeType: D3D12_DESCRIPTOR_RANGE_TYPE_SRV,
            NumDescriptors: 1,
            BaseShaderRegister: 0,
            RegisterSpace: 0,
            Flags: D3D12_DESCRIPTOR_RANGE_FLAG_DATA_VOLATILE,
            OffsetInDescriptorsFromTableStart: D3D12_DESCRIPTOR_RANGE_OFFSET_APPEND,
        };
        let params = [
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
        let mut blob: Option<ID3DBlob> = None;
        let mut err: Option<ID3DBlob> = None;
        unsafe {
            D3D12SerializeVersionedRootSignature(&rs_desc, &mut blob, Some(&mut err)).ok()?;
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
            let pso = device
                .CreateComputePipelineState(&pso_desc)
                .map_err(|e| {
                    tracing::warn!(?e, "phone_rt: CreateComputePipelineState failed");
                    e
                })
                .ok()?;

            let def_heap = D3D12_HEAP_PROPERTIES {
                Type: D3D12_HEAP_TYPE_DEFAULT,
                ..Default::default()
            };
            let uav_desc = D3D12_RESOURCE_DESC {
                Dimension: D3D12_RESOURCE_DIMENSION_BUFFER,
                Width: DETECT_RESULT_BYTES,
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
            let rb_bytes = DETECT_RESULT_BYTES * READBACK_SLOTS as u64;
            let rb_desc = D3D12_RESOURCE_DESC {
                Dimension: D3D12_RESOURCE_DIMENSION_BUFFER,
                Width: rb_bytes,
                Height: 1,
                DepthOrArraySize: 1,
                MipLevels: 1,
                Format: DXGI_FORMAT_UNKNOWN,
                SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                Layout: D3D12_TEXTURE_LAYOUT_ROW_MAJOR,
                Flags: D3D12_RESOURCE_FLAG_NONE,
                ..Default::default()
            };
            let mut readback_buf: Option<ID3D12Resource> = None;
            device
                .CreateCommittedResource(
                    &rb_heap,
                    D3D12_HEAP_FLAG_NONE,
                    &rb_desc,
                    D3D12_RESOURCE_STATE_COPY_DEST,
                    None,
                    &mut readback_buf,
                )
                .ok()?;
            let readback_buf = readback_buf?;
            let mut mapped = std::ptr::null_mut();
            readback_buf.Map(0, None, Some(&mut mapped)).ok()?;
            let words = std::slice::from_raw_parts_mut(
                mapped.cast::<u32>(),
                (rb_bytes / 4) as usize,
            );
            words.fill(0xFFFF_FFFF);

            Some(Self {
                root,
                pso,
                uav_buf,
                uav_init: false,
                readback_buf,
                readback_ptr: mapped.cast::<u32>(),
                turn: 0,
            })
        }
    }

    /// Dispatches the 16-thread white-ring detector on `src_copy` (slot 0 of `srv_heap`),
    /// copies the 16-byte result into the next readback ring slot, and reads the completed
    /// slot from 3 frames ago without stalling the GPU.
    fn record_and_read(
        &mut self,
        list: &HostList,
        srv_heap: &ID3D12DescriptorHeap,
    ) -> Option<u8> {
        let slot = (self.turn as usize) % READBACK_SLOTS;
        let pre = if self.uav_init {
            D3D12_RESOURCE_STATE_COPY_SOURCE
        } else {
            D3D12_RESOURCE_STATE_COMMON
        };
        self.uav_init = true;

        unsafe {
            let cmd = &list.list;
            cmd.ResourceBarrier(&[transition(
                &self.uav_buf,
                pre,
                D3D12_RESOURCE_STATE_UNORDERED_ACCESS,
            )]);
            cmd.SetDescriptorHeaps(&[Some(srv_heap.clone())]);
            cmd.SetComputeRootSignature(&self.root);
            cmd.SetPipelineState(&self.pso);
            cmd.SetComputeRootDescriptorTable(0, srv_heap.GetGPUDescriptorHandleForHeapStart());
            cmd.SetComputeRootUnorderedAccessView(1, self.uav_buf.GetGPUVirtualAddress());
            cmd.Dispatch(1, 1, 1);
            cmd.ResourceBarrier(&[transition(
                &self.uav_buf,
                D3D12_RESOURCE_STATE_UNORDERED_ACCESS,
                D3D12_RESOURCE_STATE_COPY_SOURCE,
            )]);
            cmd.CopyBufferRegion(
                &self.readback_buf,
                slot as u64 * DETECT_RESULT_BYTES,
                &self.uav_buf,
                0,
                DETECT_RESULT_BYTES,
            );
        }

        let detected = if self.turn >= (READBACK_SLOTS as u64 - 1) {
            let read_slot = (slot + 1) % READBACK_SLOTS;
            let base = read_slot * 4;
            let cell = unsafe { std::ptr::read_volatile(self.readback_ptr.add(base)) };
            let home_ok = unsafe { std::ptr::read_volatile(self.readback_ptr.add(base + 3)) };
            if home_ok != 0 && cell < 14 {
                Some(cell as u8)
            } else if home_ok != 0 {
                Some(CELL_HOME_NO_RING)
            } else {
                Some(CELL_NONE)
            }
        } else {
            None
        };
        self.turn = self.turn.wrapping_add(1);
        detected
    }
}

struct PhoneRtGpu {
    uploads: Vec<(ID3D12Resource, *mut u8)>,
    turn: usize,
    src_copy: ID3D12Resource,
    src_copy_init: bool,
    overlay_tex: ID3D12Resource,
    overlay_tex_init: bool,
    uploaded_overlay_gen: u64,
    srv_heap: ID3D12DescriptorHeap,
    pipe: HomeCompositePipe,
    detect: DetectCellPass,
}

unsafe impl Send for PhoneRtGpu {}

impl PhoneRtGpu {
    fn new(host: &Host) -> Option<Self> {
        let pipe = HomeCompositePipe::new(host)?;
        let detect = DetectCellPass::new(host)?;
        let bytes = u64::from(PHONE_PITCH) * u64::from(PHONE_H);
        let uploads = (0..UPLOAD_SLOTS)
            .map(|_| host.upload_buffer(crate::hostmem::Pool::Upload, bytes))
            .collect::<Option<Vec<_>>>()?;

        let heap_props = D3D12_HEAP_PROPERTIES {
            Type: D3D12_HEAP_TYPE_DEFAULT,
            ..Default::default()
        };
        let tex_desc = D3D12_RESOURCE_DESC {
            Dimension: D3D12_RESOURCE_DIMENSION_TEXTURE2D,
            Width: u64::from(PHONE_W),
            Height: PHONE_H,
            DepthOrArraySize: 1,
            MipLevels: 1,
            Format: DXGI_FORMAT_R8G8B8A8_UNORM_SRGB,
            SampleDesc: DXGI_SAMPLE_DESC {
                Count: 1,
                Quality: 0,
            },
            Layout: D3D12_TEXTURE_LAYOUT_UNKNOWN,
            Flags: D3D12_RESOURCE_FLAG_NONE,
            ..Default::default()
        };
        let mut src_copy: Option<ID3D12Resource> = None;
        let mut overlay_tex: Option<ID3D12Resource> = None;
        unsafe {
            host.device
                .CreateCommittedResource(
                    &heap_props,
                    D3D12_HEAP_FLAG_NONE,
                    &tex_desc,
                    D3D12_RESOURCE_STATE_COMMON,
                    None,
                    &mut src_copy,
                )
                .ok()?;
            host.device
                .CreateCommittedResource(
                    &heap_props,
                    D3D12_HEAP_FLAG_NONE,
                    &tex_desc,
                    D3D12_RESOURCE_STATE_COMMON,
                    None,
                    &mut overlay_tex,
                )
                .ok()?;
            let src_copy = src_copy?;
            let overlay_tex = overlay_tex?;

            let srv_heap: ID3D12DescriptorHeap = host
                .device
                .CreateDescriptorHeap(&D3D12_DESCRIPTOR_HEAP_DESC {
                    Type: D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV,
                    NumDescriptors: 2,
                    Flags: D3D12_DESCRIPTOR_HEAP_FLAG_SHADER_VISIBLE,
                    NodeMask: 0,
                })
                .ok()?;
            let inc = host
                .device
                .GetDescriptorHandleIncrementSize(D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV)
                as usize;
            let srv_desc = D3D12_SHADER_RESOURCE_VIEW_DESC {
                Format: DXGI_FORMAT_R8G8B8A8_UNORM_SRGB,
                ViewDimension: D3D12_SRV_DIMENSION_TEXTURE2D,
                Shader4ComponentMapping: D3D12_DEFAULT_SHADER_4_COMPONENT_MAPPING,
                Anonymous: D3D12_SHADER_RESOURCE_VIEW_DESC_0 {
                    Texture2D: D3D12_TEX2D_SRV {
                        MipLevels: 1,
                        ..Default::default()
                    },
                },
            };
            let h0 = srv_heap.GetCPUDescriptorHandleForHeapStart();
            let h1 = D3D12_CPU_DESCRIPTOR_HANDLE { ptr: h0.ptr + inc };
            host.device
                .CreateShaderResourceView(Some(&src_copy), Some(&srv_desc), h0);
            host.device
                .CreateShaderResourceView(Some(&overlay_tex), Some(&srv_desc), h1);

            Some(Self {
                uploads,
                turn: 0,
                src_copy,
                src_copy_init: false,
                overlay_tex,
                overlay_tex_init: false,
                uploaded_overlay_gen: 0,
                srv_heap,
                pipe,
                detect,
            })
        }
    }

    fn next_upload(&mut self, pixels: &[u8]) -> Option<&ID3D12Resource> {
        let expected = (PHONE_PITCH * PHONE_H) as usize;
        if pixels.len() != expected {
            return None;
        }
        self.turn = (self.turn + 1) % UPLOAD_SLOTS;
        let (ref res, dst) = self.uploads[self.turn];
        unsafe {
            std::ptr::copy_nonoverlapping(pixels.as_ptr(), dst, expected);
        }
        Some(res)
    }
}

/// 125 Hz home-screen hover state machine driven directly by `victory-hle::modules::gameinput`.
struct Hover125Hz {
    prev_up: bool,
    prev_down: bool,
    prev_left: bool,
    prev_right: bool,
    prev_select: bool,
    prev_back: bool,
    origin_cell: u8,
    swallow_until: Option<Instant>,
    /// Tracks how long Right/Down has been held while parked on Settings/Weather
    /// so holding the stick or D-Pad across a row ALSO slides smoothly onto Vice Play!
    hold_dir: u8, // 0=none, 1=right@settings, 2=down@weather/home
    hold_since: Option<Instant>,
}

impl Default for Hover125Hz {
    fn default() -> Self {
        Self {
            prev_up: false,
            prev_down: false,
            prev_left: false,
            prev_right: false,
            prev_select: false,
            prev_back: false,
            origin_cell: CELL_SETTINGS,
            swallow_until: None,
            hold_dir: 0,
            hold_since: None,
        }
    }
}

static HOVER_125HZ: OnceLock<Mutex<Hover125Hz>> = OnceLock::new();

fn hover_cell() -> &'static Mutex<Hover125Hz> {
    HOVER_125HZ.get_or_init(|| Mutex::new(Hover125Hz::default()))
}

/// Called every 8 ms (125 Hz) from `victory-hle::modules::gameinput` with unified
/// gamepad + keyboard state (Left Stick, D-Pad, WASD, Arrows, A/Enter/Space, B/Esc/Back).
///
/// Returns `true` when input must be swallowed from GTA VI (while hovering Vice Play,
/// while Vice Play is open, or during brief post-transition debounce).
pub(crate) fn phone_home_125hz_step(
    up: bool,
    down: bool,
    left: bool,
    right: bool,
    select: bool,
    back: bool,
) -> bool {
    let mut h = hover_cell().lock().unwrap_or_else(|e| e.into_inner());
    let up_edge = up && !h.prev_up;
    let down_edge = down && !h.prev_down;
    let left_edge = left && !h.prev_left;
    let right_edge = right && !h.prev_right;
    let select_edge = select && !h.prev_select;
    let back_edge = back && !h.prev_back;

    h.prev_up = up;
    h.prev_down = down;
    h.prev_left = left;
    h.prev_right = right;
    h.prev_select = select;
    h.prev_back = back;

    // Never interfere while the F8 Buns Mod Menu is visible.
    if victory_mods::menu::visible() {
        h.hold_dir = 0;
        h.hold_since = None;
        return false;
    }

    // If Vice Play full-screen UI / games are open, swallow ALL input from GTA VI
    // UNLESS Free-Look (`\`) is active inside Pocket-iOS!
    if crate::PHONE_VICE_PLAY_OPEN.load(Ordering::Acquire) {
        h.hold_dir = 0;
        h.hold_since = None;
        return !crate::PHONE_VPHONE_FREELOOK.load(Ordering::Acquire);
    }

    // Respect brief post-exit debounce so a closing B/Left/Up press never leaks to GTA VI.
    if let Some(until) = h.swallow_until {
        if Instant::now() < until {
            return true;
        }
        h.swallow_until = None;
    }

    let phone_up = victory_mods::phone_bridge::phone_is_up();
    if !phone_up {
        crate::PHONE_VICE_PLAY_FOCUSED.store(false, Ordering::Release);
        h.hold_dir = 0;
        h.hold_since = None;
        return false;
    }

    let live = crate::PHONE_LIVE_GRID_CELL.load(Ordering::Acquire);
    let focused = crate::PHONE_VICE_PLAY_FOCUSED.load(Ordering::Acquire);

    if focused {
        h.hold_dir = 0;
        h.hold_since = None;

        // If GPU confirms the phone left the 4x4 home screen (e.g., scripted cutscene), release.
        if live == CELL_NONE {
            crate::PHONE_VICE_PLAY_FOCUSED.store(false, Ordering::Release);
            return false;
        }

        // Pressing A / Enter / Space on our hovered Vice Play icon launches the Game Selector!
        if select_edge {
            crate::PHONE_VICE_PLAY_FOCUSED.store(false, Ordering::Release);
            crate::PHONE_VICE_PLAY_LAUNCH_REQ.store(true, Ordering::Release);
            crate::PHONE_APP_CAPTURES_INPUT.store(true, Ordering::Release);
            h.swallow_until = Some(Instant::now() + std::time::Duration::from_millis(260));
            return true;
        }

        // Pressing B / Backspace / Esc unfocuses and passes B through so GTA VI pockets the phone!
        if back_edge {
            crate::PHONE_VICE_PLAY_FOCUSED.store(false, Ordering::Release);
            crate::PHONE_APP_CAPTURES_INPUT.store(false, Ordering::Release);
            return false;
        }

        // Moving Left off Vice Play (Row 3 Col 2) -> back onto Settings (Row 3 Col 1)!
        if left_edge {
            crate::PHONE_VICE_PLAY_FOCUSED.store(false, Ordering::Release);
            crate::PHONE_UI_TAP_SFX_REQ.store(true, Ordering::Release);
            if live == CELL_SETTINGS || h.origin_cell == CELL_SETTINGS {
                // GTA VI's native ring is already parked on Settings (3,1): swallow this Left!
                h.swallow_until = Some(Instant::now() + std::time::Duration::from_millis(190));
                return true;
            }
            // Otherwise (e.g. entered from Weather/Home), pass Left through to GTA VI.
            return false;
        }

        // Moving Up off Vice Play (Row 3 Col 2) -> back onto Weather (Row 2 Col 2) / Home (2,3)!
        if up_edge {
            crate::PHONE_VICE_PLAY_FOCUSED.store(false, Ordering::Release);
            crate::PHONE_UI_TAP_SFX_REQ.store(true, Ordering::Release);
            if live == CELL_WEATHER
                || live == CELL_HOME_APP
                || h.origin_cell == CELL_WEATHER
                || h.origin_cell == CELL_HOME_APP
            {
                // GTA VI's native ring is already parked on Weather/Home: swallow this Up!
                h.swallow_until = Some(Instant::now() + std::time::Duration::from_millis(190));
                return true;
            }
            // Entered from Settings (3,1): let Up move GTA VI naturally up to Row 2!
            return false;
        }

        // Stay cleanly hovered on Vice Play (swallow held Right/Down/idle so GTA VI stays parked).
        return true;
    }

    // Not currently hovered on Vice Play: check if user is stepping ONTO Vice Play (Row 3 Col 2)
    // from Settings (Row 3 Col 1 -> Right) or Weather/Home (Row 2 Col 2/3 -> Down)!
    let want_right = live == CELL_SETTINGS && right;
    let want_down = (live == CELL_WEATHER || live == CELL_HOME_APP) && down;

    let mut hold_fire = false;
    let cur_hold_dir = if want_right {
        1u8
    } else if want_down {
        2u8
    } else {
        0u8
    };
    if cur_hold_dir != 0 {
        if h.hold_dir != cur_hold_dir {
            h.hold_dir = cur_hold_dir;
            h.hold_since = Some(Instant::now());
        } else if let Some(since) = h.hold_since
            && since.elapsed().as_millis() >= 250
        {
            hold_fire = true;
            h.hold_since = None;
        }
    } else {
        h.hold_dir = 0;
        h.hold_since = None;
    }

    let step_right_from_settings = live == CELL_SETTINGS && (right_edge || (want_right && hold_fire));
    let step_down_from_row2 =
        (live == CELL_WEATHER || live == CELL_HOME_APP) && (down_edge || (want_down && hold_fire));

    if step_right_from_settings || step_down_from_row2 {
        h.origin_cell = live;
        h.hold_dir = 0;
        h.hold_since = None;
        crate::PHONE_VICE_PLAY_FOCUSED.store(true, Ordering::Release);
        crate::PHONE_APP_CAPTURES_INPUT.store(true, Ordering::Release);
        crate::PHONE_UI_TAP_SFX_REQ.store(true, Ordering::Release);
        return true;
    }

    // Pass through to GTA VI unless tick_frame requested a brief cooldown capture.
    crate::PHONE_APP_CAPTURES_INPUT.load(Ordering::Relaxed)
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum RtMode {
    Inactive,
    HomeIcon {
        focused: bool,
        hide_ring_cell: Option<(u8, u8)>,
    },
    FullScreen,
}

struct RtSnapshot {
    mode: RtMode,
    screen_pixels: Vec<u8>,
    overlay_pixels: Vec<u8>,
    overlay_gen: u64,
}

impl Default for RtSnapshot {
    fn default() -> Self {
        Self {
            mode: RtMode::Inactive,
            screen_pixels: Vec::new(),
            overlay_pixels: Vec::new(),
            overlay_gen: 0,
        }
    }
}

static RT_SNAPSHOT: OnceLock<Mutex<RtSnapshot>> = OnceLock::new();
static RT_GPU: OnceLock<Mutex<Option<PhoneRtGpu>>> = OnceLock::new();

fn snapshot_cell() -> &'static Mutex<RtSnapshot> {
    RT_SNAPSHOT.get_or_init(|| Mutex::new(RtSnapshot::default()))
}

#[derive(Default)]
struct InputPrev {
    f6: bool,
    up: bool,
    down: bool,
    left: bool,
    right: bool,
    enter: bool,
    space: bool,
    action: bool,
    alt: bool,
    back: bool,
    pause: bool,
    mute: bool,
    pad_buttons: u16,
    pad_rt: bool,
    pad_chord: bool,
    stick_up: bool,
    stick_down: bool,
    stick_left: bool,
    stick_right: bool,
    lmb: bool,
    rmb: bool,
    tab: bool,
    f9: bool,
    f11: bool,
}

pub(super) struct PhoneOverlay {
    os: PhoneOs,
    last_frame: Instant,
    prev: InputPrev,
    was_phone_up: bool,
    pending_auto_open: Option<Instant>,
    capture_cooldown: f32,
    /// Blocks `action_pressed` right after launching Vice Play from the home icon until
    /// A / Enter / Space is released so the player always lands cleanly on the Game Selector!
    wait_select_release: bool,
    announced_ready: bool,
    cmd_last_check: Instant,
    pending_cmd_input: Option<GameInput>,
    last_overlay_focused: Option<bool>,
    /// Smooth 0.0 (portrait) -> 1.0 (90° CCW 3D landscape) blend for Geometry Dash only.
    landscape_t: f32,
}

impl PhoneOverlay {
    pub(super) fn new() -> Self {
        let os = PhoneOs::new(true);
        Self {
            os,
            last_frame: Instant::now(),
            prev: InputPrev::default(),
            was_phone_up: false,
            pending_auto_open: None,
            capture_cooldown: 0.0,
            wait_select_release: false,
            announced_ready: false,
            cmd_last_check: Instant::now(),
            pending_cmd_input: None,
            last_overlay_focused: None,
            landscape_t: 0.0,
        }
    }

    fn raise_real_3d_phone() {
        if let Ok(local) = std::env::var("LOCALAPPDATA") {
            let dir = std::path::PathBuf::from(local).join("VIctory");
            let _ = std::fs::create_dir_all(&dir);
            let _ = std::fs::write(dir.join("press.key"), "0x26\n");
        }
    }

    fn poll_cmd_file(&mut self, phone_up: bool) {
        let Ok(path) = std::env::var("VICTORY_PHONE_CMD") else {
            return;
        };
        if path.is_empty() || self.cmd_last_check.elapsed().as_millis() < 100 {
            return;
        }
        self.cmd_last_check = Instant::now();
        let Ok(text) = std::fs::read_to_string(&path) else {
            return;
        };
        let _ = std::fs::remove_file(&path);
        for raw in text.lines() {
            match raw.trim().to_ascii_lowercase().as_str() {
                "focus_icon" => {
                    self.os.set_open(false);
                    crate::PHONE_VICE_PLAY_FOCUSED.store(true, Ordering::Release);
                }
                "unfocus_icon" => {
                    crate::PHONE_VICE_PLAY_FOCUSED.store(false, Ordering::Release);
                }
                "open" => {
                    crate::PHONE_VICE_PLAY_FOCUSED.store(false, Ordering::Release);
                    if phone_up {
                        self.os.set_open(true);
                    } else {
                        Self::raise_real_3d_phone();
                        self.pending_auto_open = Some(Instant::now());
                    }
                }
                "close" => {
                    self.os.set_open(false);
                    crate::PHONE_VICE_PLAY_FOCUSED.store(false, Ordering::Release);
                    self.capture_cooldown = 0.22;
                }
                "gd" => {
                    crate::PHONE_VICE_PLAY_FOCUSED.store(false, Ordering::Release);
                    self.os.open_game_by_index(0);
                }
                "gd_play" => {
                    crate::PHONE_VICE_PLAY_FOCUSED.store(false, Ordering::Release);
                    self.os.open_game_by_index(0);
                    self.pending_cmd_input = Some(GameInput {
                        action_pressed: true,
                        action_down: true,
                        ..Default::default()
                    });
                }
                "flappy" => {
                    crate::PHONE_VICE_PLAY_FOCUSED.store(false, Ordering::Release);
                    self.os.open_game_by_index(1);
                }
                "flappy_play" => {
                    crate::PHONE_VICE_PLAY_FOCUSED.store(false, Ordering::Release);
                    self.os.open_game_by_index(1);
                    self.pending_cmd_input = Some(GameInput {
                        action_pressed: true,
                        action_down: true,
                        ..Default::default()
                    });
                }
                "ss" => {
                    crate::PHONE_VICE_PLAY_FOCUSED.store(false, Ordering::Release);
                    self.os.open_game_by_index(2);
                }
                "ss_play" => {
                    crate::PHONE_VICE_PLAY_FOCUSED.store(false, Ordering::Release);
                    self.os.open_game_by_index(2);
                    self.pending_cmd_input = Some(GameInput {
                        action_pressed: true,
                        action_down: true,
                        ..Default::default()
                    });
                }
                "jump" | "flap" => {
                    self.pending_cmd_input = Some(GameInput {
                        action_pressed: true,
                        action_down: true,
                        ..Default::default()
                    });
                }
                "alt" => {
                    self.pending_cmd_input = Some(GameInput {
                        alt_pressed: true,
                        ..Default::default()
                    });
                }
                "back" => {
                    self.pending_cmd_input = Some(GameInput {
                        back_pressed: true,
                        ..Default::default()
                    });
                }
                "down" => {
                    self.pending_cmd_input = Some(GameInput {
                        down_pressed: true,
                        ..Default::default()
                    });
                }
                "right" => {
                    self.pending_cmd_input = Some(GameInput {
                        right_pressed: true,
                        ..Default::default()
                    });
                }
                "mute" => self.os.toggle_mute(),
                _ => {}
            }
        }
    }

    fn ours_in_front() -> bool {
        let mut pid = 0u32;
        unsafe { GetWindowThreadProcessId(GetForegroundWindow(), Some(&mut pid)) };
        pid == std::process::id()
    }

    pub(crate) fn is_vphone_active(&self) -> bool {
        self.os.is_vphone_active()
    }

    fn read_pad() -> Option<(u16, bool, f32, f32)> {
        for slot in 0..4u32 {
            let mut st = XINPUT_STATE::default();
            if unsafe { XInputGetState(slot, &mut st) } == 0 {
                let lx = (f32::from(st.Gamepad.sThumbLX) / 32767.0).clamp(-1.0, 1.0);
                let ly = (f32::from(st.Gamepad.sThumbLY) / 32767.0).clamp(-1.0, 1.0);
                return Some((st.Gamepad.wButtons, st.Gamepad.bRightTrigger > 48, lx, ly));
            }
        }
        None
    }

    fn read_phone_mouse(focused: bool, landscape: bool) -> Option<(f32, f32)> {
        if !focused {
            return None;
        }
        #[repr(C)]
        struct Point {
            x: i32,
            y: i32,
        }
        #[repr(C)]
        struct WinRect {
            left: i32,
            top: i32,
            right: i32,
            bottom: i32,
        }
        #[link(name = "user32")]
        unsafe extern "system" {
            fn GetCursorPos(pt: *mut Point) -> i32;
            fn ScreenToClient(hwnd: isize, pt: *mut Point) -> i32;
            fn GetClientRect(hwnd: isize, rc: *mut WinRect) -> i32;
        }
        let hwnd = unsafe { GetForegroundWindow() }.0 as isize;
        if hwnd == 0 {
            return None;
        }
        let mut pt = Point { x: 0, y: 0 };
        let mut rc = WinRect {
            left: 0,
            top: 0,
            right: 0,
            bottom: 0,
        };
        unsafe {
            if GetCursorPos(&mut pt) == 0 || ScreenToClient(hwnd, &mut pt) == 0 || GetClientRect(hwnd, &mut rc) == 0 {
                return None;
            }
        }
        let w = (rc.right - rc.left) as f32;
        let h = (rc.bottom - rc.top) as f32;
        if w < 64.0 || h < 64.0 {
            return None;
        }
        let wx = pt.x as f32 / w;
        let wy = pt.y as f32 / h;
        if landscape {
            // 90° CCW landscape 3D phone glass bounds in normalized window coordinates.
            let u = ((wx - 0.25) / (0.82 - 0.25)).clamp(0.0, 1.0);
            let v = ((wy - 0.30) / (0.78 - 0.30)).clamp(0.0, 1.0);
            return Some((u, v));
        }
        // Perspective-aware mapping of GTA VI's real 3D in-hand smartphone glass.
        let v = ((wy - 0.168) / (0.798 - 0.168)).clamp(0.0, 1.0);
        let left_x = 0.495 + (0.448 - 0.495) * v;
        let right_x = 0.700 + (0.652 - 0.700) * v;
        let u = ((wx - left_x) / (right_x - left_x)).clamp(0.0, 1.0);
        Some((u, v))
    }

    fn poll_input(&mut self, phone_up: bool) -> GameInput {
        let focused = Self::ours_in_front();
        let key_down = |vk: i32| focused && unsafe { GetAsyncKeyState(vk) } < 0;

        let f6 = key_down(i32::from(VK_F6));
        let f6_edge = f6 && !self.prev.f6;
        self.prev.f6 = f6;

        // F9: snap real GTA VI native Camera photo (Rear or Front Selfie) -> iOS 27 Photos.app
        // F11: start/stop real GTA VI native Camera video (Rear or Front Selfie) -> iOS 27 Photos.app
        let f9 = key_down(0x78); // VK_F9
        let f9_edge = f9 && !self.prev.f9;
        self.prev.f9 = f9;
        let f11 = key_down(0x7A); // VK_F11
        let f11_edge = f11 && !self.prev.f11;
        self.prev.f11 = f11;
        if f9_edge && !self.os.is_vphone_active() {
            super::vphone_camera::trigger_native_photo();
        }
        if f11_edge && !self.os.is_vphone_active() {
            super::vphone_camera::toggle_native_video();
        }

        let vphone_active = phone_up && self.os.is_vphone_active();
        // `\` (VK_OEM_5 = 0xDC) toggles Touch Mode <-> WASD+Mouse Free-Look Mode anywhere in Pocket-iOS!
        let freelook_key = key_down(0xDC);
        let freelook_edge = freelook_key && !self.prev.tab;
        self.prev.tab = freelook_key;
        if vphone_active {
            super::vphone_camera::mark_camera_dirty();
            if freelook_edge {
                let next = !crate::PHONE_VPHONE_FREELOOK.load(Ordering::Relaxed);
                crate::PHONE_VPHONE_FREELOOK.store(next, Ordering::Release);
                victory_phone::games::vphone_ios::set_freelook(next);
            }
        } else {
            if crate::PHONE_VPHONE_FREELOOK.swap(false, Ordering::Release) {
                victory_phone::games::vphone_ios::set_freelook(false);
            }
            if crate::PHONE_VPHONE_SELFIE.swap(false, Ordering::Release) {
                victory_mods::phone_bridge::set_selfie_camera(false);
            }
        }
        let freelook = vphone_active && crate::PHONE_VPHONE_FREELOOK.load(Ordering::Relaxed);

        let up = (!freelook && key_down(i32::from(VK_UP))) || (!vphone_active && key_down(b'W' as i32));
        let down = (!freelook && key_down(i32::from(VK_DOWN))) || (!vphone_active && key_down(b'S' as i32));
        let left = (!freelook && key_down(i32::from(VK_LEFT))) || (!vphone_active && key_down(b'A' as i32));
        let right = (!freelook && key_down(i32::from(VK_RIGHT))) || (!vphone_active && key_down(b'D' as i32));
        let enter = !vphone_active && key_down(i32::from(VK_RETURN));
        // Space taps Camera shutter in Locked Free-Look Mode; types a normal space in Unlocked Touch Mode
        let space = (!vphone_active || freelook) && key_down(i32::from(VK_SPACE));
        let back = key_down(i32::from(VK_ESCAPE)) || (!vphone_active && key_down(i32::from(VK_BACK)));
        // Backspace goes Home in Locked Free-Look Mode (types normal backspace in Unlocked Touch Mode);
        // Home key & Right-Click always go Home in Pocket-iOS.
        let alt = (!vphone_active && (key_down(b'Z' as i32) || key_down(b'X' as i32)))
            || (vphone_active && (key_down(0x24) || (freelook && key_down(i32::from(VK_BACK)))));
        let pause = !vphone_active && key_down(b'P' as i32);
        let mute = !vphone_active && key_down(b'M' as i32);
        let lmb = key_down(0x01); // VK_LBUTTON
        let rmb = key_down(0x02); // VK_RBUTTON
        let lmb_edge = lmb && !self.prev.lmb;
        let rmb_edge = rmb && !self.prev.rmb;

        let up_edge = up && !self.prev.up;
        let down_edge = down && !self.prev.down;
        let left_edge = left && !self.prev.left;
        let right_edge = right && !self.prev.right;
        let back_edge = back && !self.prev.back;
        let alt_edge = alt && !self.prev.alt;
        let pause_edge = pause && !self.prev.pause;
        let mute_edge = mute && !self.prev.mute;

        let (pad_btns, pad_rt, stick_lx, stick_ly) =
            Self::read_pad().unwrap_or((0, false, 0.0, 0.0));
        let pad_edge = |bit: u16| (pad_btns & bit) != 0 && (self.prev.pad_buttons & bit) == 0;
        let pad_chord = (pad_btns & (XINPUT_GAMEPAD_LEFT_SHOULDER | XINPUT_GAMEPAD_Y))
            == (XINPUT_GAMEPAD_LEFT_SHOULDER | XINPUT_GAMEPAD_Y);
        let pad_chord_edge = pad_chord && !self.prev.pad_chord;
        let pad_y_edge = pad_edge(XINPUT_GAMEPAD_Y);
        let pad_a_edge = pad_edge(XINPUT_GAMEPAD_A);
        let pad_b_edge = pad_edge(XINPUT_GAMEPAD_B);
        let pad_x_edge = pad_edge(XINPUT_GAMEPAD_X);
        let pad_start_edge = pad_edge(XINPUT_GAMEPAD_START);
        let pad_up_edge = pad_edge(XINPUT_GAMEPAD_DPAD_UP);
        let pad_dn_edge = pad_edge(XINPUT_GAMEPAD_DPAD_DOWN);
        let pad_lt_edge = pad_edge(XINPUT_GAMEPAD_DPAD_LEFT);
        let pad_rt_edge = pad_edge(XINPUT_GAMEPAD_DPAD_RIGHT);
        let pad_rt_trig_edge = pad_rt && !self.prev.pad_rt;

        let stick_up = stick_ly > 0.55;
        let stick_down = stick_ly < -0.55;
        let stick_left = stick_lx < -0.55;
        let stick_right = stick_lx > 0.55;
        let stick_up_edge = stick_up && !self.prev.stick_up;
        let stick_dn_edge = stick_down && !self.prev.stick_down;
        let stick_lt_edge = stick_left && !self.prev.stick_left;
        let stick_rt_edge = stick_right && !self.prev.stick_right;

        let select_held = space || enter || (pad_btns & XINPUT_GAMEPAD_A) != 0 || pad_rt;
        let action = select_held || (self.os.is_open() && up);
        let action_edge = action && !self.prev.action;

        self.prev.up = up;
        self.prev.down = down;
        self.prev.left = left;
        self.prev.right = right;
        self.prev.enter = enter;
        self.prev.space = space;
        self.prev.action = action;
        self.prev.alt = alt;
        self.prev.back = back;
        self.prev.pause = pause;
        self.prev.mute = mute;
        self.prev.pad_buttons = pad_btns;
        self.prev.pad_rt = pad_rt;
        self.prev.pad_chord = pad_chord;
        self.prev.stick_up = stick_up;
        self.prev.stick_down = stick_down;
        self.prev.stick_left = stick_left;
        self.prev.stick_right = stick_right;
        self.prev.lmb = lmb;
        self.prev.rmb = rmb;

        if self.wait_select_release {
            if !select_held {
                self.wait_select_release = false;
            }
        }

        // Do not fight the F8 Buns Menu when visible.
        if victory_mods::menu::visible() {
            return GameInput::default();
        }

        // Optional shortcut: F6 / LB+Y (and Pad Y while holding the real 3D phone)
        if f6_edge || pad_chord_edge || (phone_up && pad_y_edge) {
            if phone_up {
                let next_open = !self.os.is_open();
                self.os.set_open(next_open);
                crate::PHONE_VICE_PLAY_FOCUSED.store(false, Ordering::Release);
                if !next_open {
                    self.capture_cooldown = 0.22;
                }
            } else {
                Self::raise_real_3d_phone();
                self.pending_auto_open = Some(Instant::now());
            }
            return GameInput::default();
        }

        if !phone_up || !self.os.is_open() {
            return GameInput::default();
        }

        // Vice Play is OPEN on the real 3D smartphone glass!
        if mute_edge {
            self.os.toggle_mute();
        }

        let suppress_action = self.wait_select_release;
        let pointer = if freelook {
            None
        } else {
            Self::read_phone_mouse(focused, self.os.is_landscape_active())
        };
        let wheel_delta = if freelook {
            0
        } else {
            crate::PHONE_WHEEL_DELTA.swap(0, Ordering::AcqRel)
        };
        GameInput {
            up_pressed: up_edge || pad_up_edge || stick_up_edge,
            down_pressed: down_edge || pad_dn_edge || stick_dn_edge,
            left_pressed: left_edge || pad_lt_edge || stick_lt_edge,
            right_pressed: right_edge || pad_rt_edge || stick_rt_edge,
            action_pressed: !suppress_action && (action_edge || pad_a_edge || pad_rt_trig_edge),
            action_down: !suppress_action && action,
            alt_pressed: alt_edge || pad_x_edge || (!freelook && rmb_edge),
            back_pressed: back_edge || pad_b_edge,
            pause_pressed: pause_edge || pad_start_edge,
            pointer,
            pointer_down: !freelook && lmb && pointer.is_some(),
            pointer_clicked: !freelook && lmb_edge && pointer.is_some(),
            wheel_delta,
        }
    }

    /// Ticks Vice Play OS, GPU-synced home icon hover, audio, input capture, and
    /// prepares the latest `512x1024` frame for mid-frame injection into GTA VI's
    /// real 3D smartphone render target. Draws NOTHING onto the swap chain back buffer!
    pub(super) fn tick_frame(&mut self) {
        let now = Instant::now();
        let dt = now.duration_since(self.last_frame).as_secs_f32().clamp(0.0, 0.12);
        self.last_frame = now;
        self.capture_cooldown = (self.capture_cooldown - dt).max(0.0);

        let phone_up = victory_mods::phone_bridge::phone_is_up();
        let clock_hm = victory_mods::phone_bridge::game_clock();
        if !self.announced_ready && victory_mods::phone_bridge::world_ready() {
            self.announced_ready = true;
            victory_mods::pedpool::notify(
                "Vice Play installed on your phone — Open phone & select Vice Play!",
            );
        }

        // Play subtle UI hover tick requested by the 125 Hz hover coordinator
        if crate::PHONE_UI_TAP_SFX_REQ.swap(false, Ordering::AcqRel) {
            self.os.play_ui_tap();
        }

        // Handle phone raise / pocket transitions cleanly
        if phone_up && !self.was_phone_up {
            crate::PHONE_VICE_PLAY_FOCUSED.store(false, Ordering::Release);
            if let Some(t) = self.pending_auto_open.take()
                && t.elapsed().as_secs_f32() < 5.0
            {
                self.os.set_open(true);
            }
        } else if !phone_up && self.was_phone_up {
            self.os.set_open(false);
            crate::PHONE_VICE_PLAY_FOCUSED.store(false, Ordering::Release);
            crate::PHONE_LIVE_GRID_CELL.store(CELL_NONE, Ordering::Release);
            crate::PHONE_VICE_PLAY_LAUNCH_REQ.store(false, Ordering::Release);
            self.capture_cooldown = 0.0;
            self.wait_select_release = false;
        }
        self.was_phone_up = phone_up;
        if let Some(t) = self.pending_auto_open
            && t.elapsed().as_secs_f32() >= 5.0
        {
            self.pending_auto_open = None;
        }

        // Honor A / Enter / Space launch from our hovered Vice Play icon on the 4x4 grid!
        if phone_up && crate::PHONE_VICE_PLAY_LAUNCH_REQ.swap(false, Ordering::AcqRel) {
            self.os.set_open(true);
            self.wait_select_release = true;
        }

        self.os.set_gta_state(clock_hm, phone_up, true);
        crate::PHONE_DUO_ACTIVE.store(
            self.os.display_mode() == victory_phone::DisplayMode::IphoneDuo,
            Ordering::Release,
        );
        self.poll_cmd_file(phone_up);

        let was_open = self.os.is_open();
        let mut input = self.poll_input(phone_up);
        if let Some(cmd_in) = self.pending_cmd_input.take() {
            input.up_pressed |= cmd_in.up_pressed;
            input.down_pressed |= cmd_in.down_pressed;
            input.left_pressed |= cmd_in.left_pressed;
            input.right_pressed |= cmd_in.right_pressed;
            input.action_pressed |= cmd_in.action_pressed;
            input.action_down |= cmd_in.action_down;
            input.alt_pressed |= cmd_in.alt_pressed;
            input.back_pressed |= cmd_in.back_pressed;
            input.pause_pressed |= cmd_in.pause_pressed;
        }
        self.os.update(dt, &input);

        // Returning from Vice Play to the 4x4 home screen keeps Vice Play hovered (just like
        // exiting any native GTA VI app!) with a short debounce so B doesn't pocket the phone.
        if was_open && !self.os.is_open() {
            self.capture_cooldown = self.capture_cooldown.max(0.24);
            let live = crate::PHONE_LIVE_GRID_CELL.load(Ordering::Acquire);
            if phone_up && live != CELL_NONE {
                crate::PHONE_VICE_PLAY_FOCUSED.store(true, Ordering::Release);
            }
            if let Ok(mut h) = hover_cell().lock() {
                h.swallow_until = Some(Instant::now() + std::time::Duration::from_millis(240));
            }
        }

        let is_open = self.os.is_open();
        let want_landscape = phone_up && self.os.is_landscape_active();
        if !phone_up {
            self.landscape_t = 0.0;
        } else {
            let speed = dt / 0.26;
            if want_landscape {
                self.landscape_t = (self.landscape_t + speed).min(1.0);
            } else {
                self.landscape_t = (self.landscape_t - speed).max(0.0);
            }
        }
        victory_mods::phone_bridge::set_landscape_progress(self.landscape_t);

        let focused = phone_up && !is_open && crate::PHONE_VICE_PLAY_FOCUSED.load(Ordering::Acquire);
        crate::PHONE_VICE_PLAY_OPEN.store(phone_up && is_open, Ordering::Release);

        let capture = phone_up && (is_open || focused || self.capture_cooldown > 0.0);
        crate::PHONE_APP_CAPTURES_INPUT.store(capture, Ordering::Release);

        // Publish CPU snapshot for mid-frame D3D12 injection into GTA VI's 512x1024 phone RT
        let mut snap = snapshot_cell().lock().unwrap_or_else(|e| e.into_inner());
        if !phone_up {
            // Pocketed: forget the screen draw's vertex buffer / pipeline so
            // a reused GPU address can never suppress an unrelated mesh.
            crate::PHONE_SCREEN_VB.store(0, Ordering::Release);
            crate::PHONE_SCREEN_PIPE.store(0, Ordering::Release);
            snap.mode = RtMode::Inactive;
            return;
        }
        if is_open {
            if want_landscape {
                // Render Geometry Dash in true 1024x512 widescreen landscape and rotate 90°
                // to match the 90° CCW-rotated real 3D GTA VI smartphone mesh!
                let canvas = self.os.render_screen(PHONE_H, PHONE_W);
                let byte_len = (PHONE_W * PHONE_H * 4) as usize;
                if snap.screen_pixels.len() != byte_len {
                    snap.screen_pixels.resize(byte_len, 0);
                }
                let src = &canvas.pixels;
                let dst = &mut snap.screen_pixels;
                let pw = PHONE_W as usize; // 512
                let ph = PHONE_H as usize; // 1024
                // Block-tiled transpose for fast L1 cache locality (~0.3 ms):
                // dst(px, py) = src(lx = py, ly = (pw - 1) - px)
                const TILE: usize = 32;
                for ty in (0..ph).step_by(TILE) {
                    let y_end = (ty + TILE).min(ph);
                    for tx in (0..pw).step_by(TILE) {
                        let x_end = (tx + TILE).min(pw);
                        for py in ty..y_end {
                            let dst_row = py * pw;
                            for px in tx..x_end {
                                let ly = (pw - 1) - px;
                                let s_off = (ly * ph + py) * 4;
                                let d_off = (dst_row + px) * 4;
                                dst[d_off..d_off + 4].copy_from_slice(&src[s_off..s_off + 4]);
                            }
                        }
                    }
                }
            } else {
                let canvas = self.os.render_screen(PHONE_W, PHONE_H);
                if snap.screen_pixels.len() != canvas.pixels.len() {
                    snap.screen_pixels.resize(canvas.pixels.len(), 0);
                }
                snap.screen_pixels.copy_from_slice(&canvas.pixels);
            }
            snap.mode = RtMode::FullScreen;
        } else {
            if self.last_overlay_focused != Some(focused) || snap.overlay_pixels.is_empty() {
                let ov = self.os.render_home_icon_overlay(focused);
                if snap.overlay_pixels.len() != ov.pixels.len() {
                    snap.overlay_pixels.resize(ov.pixels.len(), 0);
                }
                snap.overlay_pixels.copy_from_slice(&ov.pixels);
                snap.overlay_gen = snap.overlay_gen.wrapping_add(1).max(1);
                self.last_overlay_focused = Some(focused);
            }
            let live = crate::PHONE_LIVE_GRID_CELL.load(Ordering::Acquire);
            let hide_ring_cell = if focused && live < 14 {
                Some((live / 4, live % 4))
            } else {
                None
            };
            snap.mode = RtMode::HomeIcon {
                focused,
                hide_ring_cell,
            };
        }
    }
}

/// Mid-frame D3D12 injection into GTA VI's real `512x1024 DXGI_FORMAT_R8G8B8A8_UNORM_SRGB`
/// 3D smartphone screen render target.
///
/// Called from `draw.rs::State::set_targets` (on switching away from the `512x1024` RT)
/// and `draw.rs::State::flush_phone_rt` (on command list close) — right AFTER Scaleform
/// finishes drawing the phone UI and BEFORE the 3D phone mesh samples it into the G-buffer!
///
/// Returns `true` if graphics/compute pipeline/RTV/heap state was touched (so `State`
/// invalidates its cached bindings), or `false` if only copy commands ran.
pub(crate) fn inject_into_phone_rt(
    list: &HostList,
    copy: &std::sync::Arc<crate::resource::HostTexture>,
) -> bool {
    if !victory_mods::phone_bridge::phone_is_up() {
        return false;
    }
    let Some(host) = crate::host::host() else {
        return false;
    };

    let (mode, full_pixels, overlay_pixels, overlay_gen) = {
        let snap = snapshot_cell().lock().unwrap_or_else(|e| e.into_inner());
        match snap.mode {
            RtMode::Inactive => return false,
            RtMode::FullScreen => {
                if snap.screen_pixels.len() != (PHONE_PITCH * PHONE_H) as usize {
                    return false;
                }
                (RtMode::FullScreen, Some(snap.screen_pixels.clone()), None, 0)
            }
            RtMode::HomeIcon {
                focused,
                hide_ring_cell,
            } => {
                if snap.overlay_pixels.len() != (PHONE_PITCH * PHONE_H) as usize {
                    return false;
                }
                (
                    RtMode::HomeIcon {
                        focused,
                        hide_ring_cell,
                    },
                    None,
                    Some(snap.overlay_pixels.clone()),
                    snap.overlay_gen,
                )
            }
        }
    };

    let gpu_cell = RT_GPU.get_or_init(|| Mutex::new(None));
    let mut guard = gpu_cell.lock().unwrap_or_else(|e| e.into_inner());
    if guard.is_none() {
        *guard = PhoneRtGpu::new(host);
    }
    let Some(gpu) = guard.as_mut() else {
        return false;
    };

    let layout = list
        .layout_now(copy)
        .unwrap_or(crate::barriers::LAYOUT_RENDER_TARGET);

    match mode {
        RtMode::Inactive => false,
        RtMode::FullScreen => {
            let Some(pixels) = full_pixels else {
                return false;
            };
            let Some(upload_res) = gpu.next_upload(&pixels) else {
                return false;
            };
            let [to_copy, from_copy] = crate::barriers::around(
                &copy.texture,
                crate::barriers::WHOLE,
                layout,
                crate::barriers::ACCESS_COPY_DEST,
            );
            crate::barriers::record_textures(&list.list, std::slice::from_ref(&to_copy));
            unsafe {
                let from = D3D12_TEXTURE_COPY_LOCATION {
                    pResource: std::mem::transmute_copy(upload_res),
                    Type: D3D12_TEXTURE_COPY_TYPE_PLACED_FOOTPRINT,
                    Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 {
                        PlacedFootprint: D3D12_PLACED_SUBRESOURCE_FOOTPRINT {
                            Offset: 0,
                            Footprint: D3D12_SUBRESOURCE_FOOTPRINT {
                                Format: DXGI_FORMAT_R8G8B8A8_UNORM_SRGB,
                                Width: PHONE_W,
                                Height: PHONE_H,
                                Depth: 1,
                                RowPitch: PHONE_PITCH,
                            },
                        },
                    },
                };
                let to = D3D12_TEXTURE_COPY_LOCATION {
                    pResource: std::mem::transmute_copy(&copy.texture),
                    Type: D3D12_TEXTURE_COPY_TYPE_SUBRESOURCE_INDEX,
                    Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 {
                        SubresourceIndex: 0,
                    },
                };
                list.list.CopyTextureRegion(&to, 0, 0, 0, &from, None);
            }
            crate::barriers::record_textures(&list.list, std::slice::from_ref(&from_copy));
            list.hold(Box::new(copy.clone()));
            false
        }
        RtMode::HomeIcon {
            focused,
            hide_ring_cell,
        } => {
            // 1. Upload transparent Vice Play home icon overlay whenever focused state changed
            if gpu.uploaded_overlay_gen != overlay_gen
                && let Some(ov_pixels) = overlay_pixels
            {
                let ov_pre = if gpu.overlay_tex_init {
                    D3D12_RESOURCE_STATE_PIXEL_SHADER_RESOURCE
                } else {
                    D3D12_RESOURCE_STATE_COMMON
                };
                let ov_tex = gpu.overlay_tex.clone();
                if let Some(upload_res) = gpu.next_upload(&ov_pixels) {
                    unsafe {
                        list.list.ResourceBarrier(&[transition(
                            &ov_tex,
                            ov_pre,
                            D3D12_RESOURCE_STATE_COPY_DEST,
                        )]);
                        let from = D3D12_TEXTURE_COPY_LOCATION {
                            pResource: std::mem::transmute_copy(upload_res),
                            Type: D3D12_TEXTURE_COPY_TYPE_PLACED_FOOTPRINT,
                            Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 {
                                PlacedFootprint: D3D12_PLACED_SUBRESOURCE_FOOTPRINT {
                                    Offset: 0,
                                    Footprint: D3D12_SUBRESOURCE_FOOTPRINT {
                                        Format: DXGI_FORMAT_R8G8B8A8_UNORM_SRGB,
                                        Width: PHONE_W,
                                        Height: PHONE_H,
                                        Depth: 1,
                                        RowPitch: PHONE_PITCH,
                                    },
                                },
                            },
                        };
                        let to = D3D12_TEXTURE_COPY_LOCATION {
                            pResource: std::mem::transmute_copy(&ov_tex),
                            Type: D3D12_TEXTURE_COPY_TYPE_SUBRESOURCE_INDEX,
                            Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 {
                                SubresourceIndex: 0,
                            },
                        };
                        list.list.CopyTextureRegion(&to, 0, 0, 0, &from, None);
                        list.list.ResourceBarrier(&[transition(
                            &ov_tex,
                            D3D12_RESOURCE_STATE_COPY_DEST,
                            D3D12_RESOURCE_STATE_PIXEL_SHADER_RESOURCE,
                        )]);
                    }
                    gpu.overlay_tex_init = true;
                    gpu.uploaded_overlay_gen = overlay_gen;
                }
            }
            if !gpu.overlay_tex_init {
                return false;
            }

            // 2. Snapshot GTA VI's untouched Scaleform 512x1024 RT into `src_copy`
            let [to_src, from_src] = crate::barriers::around(
                &copy.texture,
                crate::barriers::WHOLE,
                layout,
                crate::barriers::ACCESS_COPY_SOURCE,
            );
            crate::barriers::record_textures(&list.list, std::slice::from_ref(&to_src));
            let src_pre = if gpu.src_copy_init {
                D3D12_RESOURCE_STATE_NON_PIXEL_SHADER_RESOURCE
                    | D3D12_RESOURCE_STATE_PIXEL_SHADER_RESOURCE
            } else {
                D3D12_RESOURCE_STATE_COMMON
            };
            gpu.src_copy_init = true;
            unsafe {
                list.list.ResourceBarrier(&[transition(
                    &gpu.src_copy,
                    src_pre,
                    D3D12_RESOURCE_STATE_COPY_DEST,
                )]);
                list.list.CopyResource(&gpu.src_copy, &copy.texture);
                list.list.ResourceBarrier(&[transition(
                    &gpu.src_copy,
                    D3D12_RESOURCE_STATE_COPY_DEST,
                    D3D12_RESOURCE_STATE_NON_PIXEL_SHADER_RESOURCE
                        | D3D12_RESOURCE_STATE_PIXEL_SHADER_RESOURCE,
                )]);
            }
            crate::barriers::record_textures(&list.list, std::slice::from_ref(&from_src));

            // 3. Run 16-thread GPU white-ring detector on `src_copy` (zero-stall async readback!)
            if let Some(detected_cell) = gpu.detect.record_and_read(list, &gpu.srv_heap) {
                let prev = crate::PHONE_LIVE_GRID_CELL.swap(detected_cell, Ordering::Release);
                if prev != detected_cell {
                    tracing::info!(prev, detected_cell, "phone_rt: live 4x4 grid cell changed");
                }
            }

            // 4. Alpha-blend Vice Play app icon (+ white ring + pill when focused) onto GTA VI's RT
            let rt_bracket = if layout != crate::barriers::LAYOUT_RENDER_TARGET {
                let [to_rt, from_rt] = crate::barriers::around(
                    &copy.texture,
                    crate::barriers::WHOLE,
                    layout,
                    crate::barriers::ACCESS_RENDER_TARGET,
                );
                crate::barriers::record_textures(&list.list, std::slice::from_ref(&to_rt));
                Some(from_rt)
            } else {
                None
            };
            let rtv_desc = D3D12_RENDER_TARGET_VIEW_DESC {
                Format: DXGI_FORMAT_R8G8B8A8_UNORM_SRGB,
                ViewDimension: D3D12_RTV_DIMENSION_TEXTURE2D,
                Anonymous: D3D12_RENDER_TARGET_VIEW_DESC_0 {
                    Texture2D: D3D12_TEX2D_RTV {
                        MipSlice: 0,
                        PlaneSlice: 0,
                    },
                },
            };
            let rtv = host.rtv(0, Some(&copy.texture), Some(&rtv_desc));
            // Always prefer the freshest live GPU cell when masking GTA VI's native ring!
            let live_now = crate::PHONE_LIVE_GRID_CELL.load(Ordering::Acquire);
            let hide_cell = if focused && live_now < 14 {
                Some((live_now / 4, live_now % 4))
            } else {
                hide_ring_cell
            };
            let (hide_cx, hide_cy) = match hide_cell {
                Some((r, c)) if (r as usize) < 4 && (c as usize) < 4 => {
                    (GRID_COL_X[c as usize], GRID_ROW_Y[r as usize])
                }
                _ => (0.0, 0.0),
            };
            let duo = crate::PHONE_DUO_ACTIVE.load(Ordering::Acquire);
            let params: [f32; 4] = [if focused { 1.0 } else { 0.0 }, hide_cx, hide_cy, if duo { 1.0 } else { 0.0 }];
            unsafe {
                let cmd = &list.list;
                cmd.OMSetRenderTargets(1, Some(&rtv), false, None);
                cmd.SetDescriptorHeaps(&[Some(gpu.srv_heap.clone())]);
                cmd.SetGraphicsRootSignature(&gpu.pipe.root);
                cmd.SetPipelineState(&gpu.pipe.pso);
                cmd.SetGraphicsRoot32BitConstants(0, 4, params.as_ptr().cast(), 0);
                cmd.SetGraphicsRootDescriptorTable(
                    1,
                    gpu.srv_heap.GetGPUDescriptorHandleForHeapStart(),
                );
                cmd.IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
                cmd.RSSetViewports(&[D3D12_VIEWPORT {
                    TopLeftX: 0.0,
                    TopLeftY: 0.0,
                    Width: PHONE_W as f32,
                    Height: PHONE_H as f32,
                    MinDepth: 0.0,
                    MaxDepth: 1.0,
                }]);
                cmd.RSSetScissorRects(&[windows::Win32::Foundation::RECT {
                    left: 0,
                    top: 0,
                    right: PHONE_W as i32,
                    bottom: PHONE_H as i32,
                }]);
                cmd.DrawInstanced(3, 1, 0, 0);
            }
            if let Some(from_rt) = rt_bracket {
                crate::barriers::record_textures(&list.list, std::slice::from_ref(&from_rt));
            }
            list.hold(Box::new(copy.clone()));
            true
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use victory_phone::{Canvas, Color, Rect};

    #[test]
    fn phone_rt_gpu_builds() {
        let Some(host) = crate::host::host() else {
            eprintln!("no D3D12 host");
            return;
        };
        assert!(
            compile_hlsl(HOME_COMPOSITE_HLSL, s!("phone_rt_home"), s!("vs"), s!("vs_5_1")).is_some(),
            "VS compile failed"
        );
        assert!(
            compile_hlsl(HOME_COMPOSITE_HLSL, s!("phone_rt_home"), s!("ps"), s!("ps_5_1")).is_some(),
            "PS compile failed"
        );
        assert!(
            compile_hlsl(DETECT_CELL_HLSL, s!("phone_rt_detect"), s!("cs_detect"), s!("cs_5_1")).is_some(),
            "CS compile failed"
        );
        assert!(HomeCompositePipe::new(host).is_some(), "HomeCompositePipe::new failed");
        assert!(DetectCellPass::new(host).is_some(), "DetectCellPass::new failed");
        assert!(PhoneRtGpu::new(host).is_some(), "PhoneRtGpu::new failed");
    }

    #[test]
    fn detect_cs_finds_selected_cell_on_gpu() {
        let Some(host) = crate::host::host() else {
            return;
        };
        let mut gpu = PhoneRtGpu::new(host).expect("PhoneRtGpu::new");

        let run_case = |gpu: &mut PhoneRtGpu, home: bool, selected_cell: Option<usize>| -> (u32, f32, u32) {
            let mut c = Canvas::new(PHONE_W, PHONE_H);
            if home {
                // Realistic GTA VI phone wallpaper gradient
                c.fill_gradient_v(
                    Rect::new(0.0, 0.0, PHONE_W as f32, PHONE_H as f32),
                    Color::rgb(148, 152, 168),
                    Color::rgb(138, 174, 156),
                );
                // 3 native anchor icons: Green Phone (0,3), Red News (2,1), Blue Weather (2,2)
                c.fill_ellipse(GRID_COL_X[3], GRID_ROW_Y[0], 37.5, 42.0, Color::rgb(42, 178, 74));
                c.fill_ellipse(GRID_COL_X[1], GRID_ROW_Y[2], 37.5, 42.0, Color::rgb(220, 32, 36));
                c.fill_ellipse(GRID_COL_X[2], GRID_ROW_Y[2], 37.5, 42.0, Color::rgb(46, 154, 232));
                if let Some(cell) = selected_cell {
                    let r = cell / 4;
                    let col = cell % 4;
                    c.stroke_ellipse(GRID_COL_X[col], GRID_ROW_Y[r], 43.5, 48.8, 3.2, Color::WHITE);
                }
            } else {
                // Non-home screen (dark Fitness app)
                c.clear(Color::rgb(14, 16, 20));
            }

            let list = host.new_list().expect("new_list");
            let pre = if gpu.src_copy_init {
                D3D12_RESOURCE_STATE_NON_PIXEL_SHADER_RESOURCE
                    | D3D12_RESOURCE_STATE_PIXEL_SHADER_RESOURCE
            } else {
                D3D12_RESOURCE_STATE_COMMON
            };
            gpu.src_copy_init = true;
            let src_copy = gpu.src_copy.clone();
            let up = gpu.next_upload(&c.pixels).expect("upload");
            unsafe {
                list.list.ResourceBarrier(&[transition(
                    &src_copy,
                    pre,
                    D3D12_RESOURCE_STATE_COPY_DEST,
                )]);
                let from = D3D12_TEXTURE_COPY_LOCATION {
                    pResource: std::mem::transmute_copy(up),
                    Type: D3D12_TEXTURE_COPY_TYPE_PLACED_FOOTPRINT,
                    Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 {
                        PlacedFootprint: D3D12_PLACED_SUBRESOURCE_FOOTPRINT {
                            Offset: 0,
                            Footprint: D3D12_SUBRESOURCE_FOOTPRINT {
                                Format: DXGI_FORMAT_R8G8B8A8_UNORM_SRGB,
                                Width: PHONE_W,
                                Height: PHONE_H,
                                Depth: 1,
                                RowPitch: PHONE_PITCH,
                            },
                        },
                    },
                };
                let to = D3D12_TEXTURE_COPY_LOCATION {
                    pResource: std::mem::transmute_copy(&src_copy),
                    Type: D3D12_TEXTURE_COPY_TYPE_SUBRESOURCE_INDEX,
                    Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 { SubresourceIndex: 0 },
                };
                list.list.CopyTextureRegion(&to, 0, 0, 0, &from, None);
                list.list.ResourceBarrier(&[transition(
                    &src_copy,
                    D3D12_RESOURCE_STATE_COPY_DEST,
                    D3D12_RESOURCE_STATE_NON_PIXEL_SHADER_RESOURCE
                        | D3D12_RESOURCE_STATE_PIXEL_SHADER_RESOURCE,
                )]);
            }
            let write_slot = (gpu.detect.turn as usize) % READBACK_SLOTS;
            let _ = gpu.detect.record_and_read(&list, &gpu.srv_heap);
            list.close();
            host.execute(&[&list]);
            let base = write_slot * 4;
            unsafe {
                let cell = std::ptr::read_volatile(gpu.detect.readback_ptr.add(base));
                let score = f32::from_bits(std::ptr::read_volatile(gpu.detect.readback_ptr.add(base + 1)));
                let home_ok = std::ptr::read_volatile(gpu.detect.readback_ptr.add(base + 3));
                (cell, score, home_ok)
            }
        };

        assert_eq!(run_case(&mut gpu, true, Some(0)).0, 0, "Should detect WhatUp (0,0)");
        assert_eq!(run_case(&mut gpu, true, Some(10)).0, 10, "Should detect Weather (2,2)");
        assert_eq!(run_case(&mut gpu, true, Some(13)).0, 13, "Should detect Settings (3,1)");
        let (non_home_cell, _, home_ok) = run_case(&mut gpu, false, None);
        assert_eq!(home_ok, 0, "Non-home screen should report home_ok=0");
        assert_eq!(non_home_cell, 0xFFFF_FFFF, "Non-home screen should report 0xFFFFFFFF");
    }
}
