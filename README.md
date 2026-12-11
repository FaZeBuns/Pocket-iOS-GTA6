<h1 align="center">Pocket-iOS for GTA VI</h1>

<p align="center">
  <a href="https://github.com/FaZeBuns/Pocket-iOS-GTA6/releases/latest/download/Pocket-iOS.exe.zip">
    <img src="assets/download-button.svg" alt="Download Pocket-iOS v1.1.0 (.ZIP)" width="480" />
  </a>
</p>

<p align="center">
  <a href="https://github.com/larpcity/larp">
    <img src="https://img.shields.io/badge/LarpCity%20(larpcity%2Flarp)-181717?style=for-the-badge&logo=github&logoColor=white" alt="LarpCity GitHub" height="36" />
  </a>
  &nbsp;
  <a href="https://github.com/atomsprout/vphone-windows">
    <img src="https://img.shields.io/badge/vphone--windows%20(atomsprout)-181717?style=for-the-badge&logo=github&logoColor=white" alt="vphone-windows GitHub" height="36" />
  </a>
  &nbsp;
  <a href="IPA/README.md">
    <img src="https://img.shields.io/badge/Install%20Custom%20IPAs-007AFF?style=for-the-badge&logo=apple&logoColor=white" alt="Install Custom IPAs Guide" height="36" />
  </a>
</p>

<p align="center">
  <img src="assets/preview.jpg" alt="Real iOS 27 Lock Screen running on GTA VI's 3D in-hand smartphone" width="380" />
</p>

<p align="center">
  Run <strong>real virtual iOS 27</strong> directly on <strong>GTA VI's real 3D in-hand smartphone</strong> — with <strong>zero second desktop windows, zero AirPlay, and zero window-capture hacks</strong>.
</p>

<table align="center">
  <tr>
    <td align="center"><img src="assets/shot-youtube.jpg" width="190" alt="YouTube in Safari on GTA VI 3D Phone" /><br/><sub><b>YouTube in Safari</b></sub></td>
    <td align="center"><img src="assets/shot-control-center.jpg" width="190" alt="iOS 27 Control Center" /><br/><sub><b>iOS 27 Control Center</b></sub></td>
    <td align="center"><img src="assets/shot-settings.jpg" width="190" alt="iOS 27 Settings" /><br/><sub><b>iOS 27 Settings</b></sub></td>
    <td align="center"><img src="assets/shot-crossy-road.jpg" width="190" alt="Crossy Road on GTA VI 3D Phone" /><br/><sub><b>Sideloaded iOS Games</b></sub></td>
  </tr>
</table>

<p align="center">
  <img src="assets/shot-btd6-landscape.jpg" alt="Auto 3D Landscape Mode — Bloons TD 6 on GTA VI 3D Phone" width="620" /><br/>
  <sub><b>Automatic 3D Landscape Rotation (Bloons TD 6)</b></sub>
</p>

---

## Highlights (v1.1.0)

- **100% In-Game 3D Phone Rendering:** A custom headless Vulkan presenter (`REIMS_VGPU_SHM=1`) inside `reims-vgpu` writes 60 FPS BGRA frames straight into Windows Named Shared Memory (`Local\GTA6_VPhone_FB`), and GTA VI's D3D12 phone render target (`512×1024`) composites it directly onto Jason/Lucia's 3D smartphone glass.
- **Live GTA VI → iOS 27 Camera (`F9` Photo / `F11` Video):** Streams GTA VI's real native Camera viewfinder (both Rear & Front Selfie!) into iOS 27's virtual camera (`vsock` 1338) and saves real photos & 1280×720 H.264 `.MOV` videos directly into iOS 27's **Photos.app** Camera Roll — with a synced white shutter flash (`F9`) and pulsing red recording dot (`F11`).
- **Live GTA VI → iOS 27 GPS (CoreLocation):** Tracks your player's live world position in GTA VI and warps Leonida onto real-world South Florida via a 2D Thin-Plate Spline control mesh (South Pointe Pier, Miami Beach, Haulover Cut, Bayside Marketplace, Airport, Everglades, Keys) — Apple Maps, Weather, and Safari follow you as you walk or drive! *(Optional `pocket_gps_anchors.txt` beside `larp.exe` for custom landmarks.)*
- **Mouse Scroll Wheel Pinch Zoom & `\` Free-Look Mode:** Scroll Up/Down over the 3D iPhone glass sends native 2-finger pinch zoom in/out (Apple Maps, Photos, Safari), and pressing **`\`** toggles Free-Look Mode so you can walk and look around in GTA VI with WASD + Mouse while holding up the live iPhone.
- **Duplex iOS Audio + Microphone:** Full `virtio-sound-pci` playback & mic input (`streams=2`) for iOS videos, games, and voice/camera apps.
- **Latest LarpCity v1.3.1+ & Leonida Buns Menu 0.5.6:** Built on latest `larpcity/larp` `main` (100+ upstream fixes + updated `shader-replace` shaders) and Leonida Buns Menu 0.5.6 (smooth no-clip ramps, ballistic coast, 3s-hang fix).
- **Zero-Latency Shared-Memory Input & Auto 3D Landscape Rotation:** Lock-free ring buffer (`Local\GTA6_VPhone_Input`) feeds direct mouse taps/drags, multi-touch pinch zoom, full USB HID keyboard typing (`A–Z`, `0–9`, `Space`, `Backspace`, `Enter`, punctuation), and Arrow-key game swipes straight into QEMU. Automatically rotates GTA VI's 3D smartphone 90° for landscape iOS apps.
- **Persistent iPhone Storage & Drag-and-Drop IPA Sideloading:** Runs directly off your persistent APFS `Disk.img` (cleanly flushed on exit) — drag any decrypted `.ipa` file onto `Pocket-iOS.exe` or `IPA\Install-IPA.bat`.

---

## Architecture

```mermaid
flowchart LR
    QEMU["Headless QEMU (vphone-windows)\nREIMS_VGPU_SHM=1 • Zero Windows"] -->|"60 FPS BGRA\nLocal\\GTA6_VPhone_FB"| LARP["GTA VI (LarpCity D3D12)\n3D Phone RT 512x1024"]
    LARP -->|"Mouse Touch + USB HID Keys\nLocal\\GTA6_VPhone_Input"| QEMU
    LARP <-->|"vphoned RPC (127.0.0.1:4456)\nUnlock • Home • Orientation"| QEMU
```

---

## Quick Start (1-Click `Pocket-iOS.exe` — Drag & Drop)

1. Download **`Pocket-iOS.exe.zip`** using the green button above (or from the [Releases](https://github.com/FaZeBuns/Pocket-iOS-GTA6/releases) tab) and extract it.
   - *(Optional)* Drop any decrypted `.ipa` apps or games into the **`IPA/`** folder next to `Pocket-iOS.exe` — **`Pocket-iOS.exe` automatically checks `IPA/` on every launch** and installs any newly added `.ipa` files for you!
2. **Drag your GTA VI folder** (`game_scarlett_master.exe`) and **your virtual iOS 27 VM folder** (`Disk.img`) onto **`Pocket-iOS.exe`** — or just double-click **`Pocket-iOS.exe`** and pick them once in the Windows folder picker!
3. On first launch, **`Pocket-iOS.exe` automatically**:
   - Preloads every `.ipa` in **`IPA/`** onto your persistent `Disk.img` (automatically applying the Battle Cats `SIGBUS` fix and PvZ2 `99.9.9` update-popup bypass!).
   - Pre-boots headless iOS 27 (`REIMS_VGPU_SHM=1`, zero desktop windows), syncs the clock, enables AssistiveTouch, and unlocks to the iOS Home Screen while GTA VI loads.
   - Launches GTA VI and cleanly shuts down & flushes `Disk.img` when you exit!
4. To add more games anytime, just **drag any `.ipa` file onto `Pocket-iOS.exe`** or **`IPA\Install-IPA.bat`** (see [IPA/README.md](IPA/README.md)).

### Prerequisites
1. **GTA VI Xbox Series build** (`game_scarlett_master.exe`) running via **[LarpCity (`larpcity/larp`)](https://github.com/larpcity/larp)**
2. **Virtual iOS 27 VM** built with **[`atomsprout/vphone-windows`](https://github.com/atomsprout/vphone-windows)** (your VM folder containing `Disk.img`, `nvram.bin`, `ecid`, `config.plist`)
3. **Python 3** installed on Windows (for `vphoned.py` and background pre-warming)

---

## In-Game Controls

| Input | Action |
|---|---|
| **Up Arrow / B / D-Pad Up** | Pull out GTA VI's 3D smartphone |
| **Hover Row 4 Col 3 (`POCKET-iOS`) + A / Space** | Open Pocket-iOS directly |
| **Mouse Click / Drag** | Tap & swipe directly on the 3D iPhone screen |
| **Mouse Scroll Wheel Up / Down** | 2-finger pinch Zoom In / Zoom Out (Maps, Photos, Safari) |
| **Keyboard (`A–Z`, `0–9`, `Space`, `Backspace`, `Enter`)** | Type natively in Safari, Settings, X, and iOS apps |
| **Arrow Keys** | Quick directional game swipes (Subway Surfers, Crossy Road, etc.) |
| **`\` (Backslash)** | Toggle Free-Look Mode (walk/look in GTA VI with WASD + Mouse while holding iPhone) |
| **F9** *(in GTA VI native Camera)* | Snap real Rear / Front Selfie photo → iOS 27 **Photos.app** (white flash) |
| **F11** *(in GTA VI native Camera)* | Start / Stop real H.264 `.MOV` video → iOS 27 **Photos.app** (pulsing red dot) |
| **Right-Click / Home Key / Controller X** | Native iOS Home button (exit current iOS app) |
| **Esc / Controller B** | Exit Pocket-iOS back to GTA VI's native phone home |

---

## Building From Source

### 1. Build Headless SHM `qemu-system-aarch64.exe` (`vphone-windows`)
```bash
git clone --recursive https://github.com/atomsprout/vphone-windows.git
cd vphone-windows/external/reims-vgpu
git apply /path/to/Pocket-iOS-GTA6/patches/reims-vgpu-shm.patch
cd ../..
# In MSYS2 CLANG64 shell with Rust nightly (x86_64-pc-windows-gnullvm):
bash build/build.sh --no-pgo
```
Copy `_work/out/qemu-release/qemu-system-aarch64.exe` into your `vphone-runtime/app/bin/` folder.

### 2. Build Pocket-iOS `larp.exe`
Copy the Rust files from `src/` into your LarpCity workspace:
- `src/victory-phone/` → `runtime/crates/victory-phone/src/` (`vphone_ios.rs` under `games/`)
- `src/larp-gpu/phone_overlay.rs`, `vphone_camera.rs`, `vphone_gps.rs` → `runtime/crates/larp-gpu/src/host/`
- `src/victory-mods/phone_bridge.rs` → `runtime/crates/victory-mods/src/phone_bridge.rs`

Then build:
```powershell
cargo build --release -p larp
```

---

## Compatibility Notes
- **Works great:** Safari (live internet over QEMU slirp), Apple Maps & Weather (live GTA VI GPS), Camera & Photos (live GTA VI `F9`/`F11` capture), Settings, AssistiveTouch, and decrypted Metal / Unity / UIKit apps & games (**Flappy Bird**, **X / Twitter**, **Minecraft**, **Subway Surfers**, **Bloons TD 6**, **Plants vs. Zombies 2**, **The Battle Cats**, **Crossy Road**, **Temple Run 2**, **Vampire Survivors**, etc.).
- **Upstream `vphone` limitations:**
  - **App Store / Apple ID / iMessage** cannot connect on virtual iOS (requires physical Secure Enclave / FairPlay hardware attestation). Use `Install-IPA.bat` to sideload decrypted `.ipa` files.
  - **Legacy OpenGL ES 2.0-only games** (e.g., Geometry Dash, Jetpack Joyride) fail `EAGLContext` creation because Apple's paravirtualized GPU (`AppleParavirtGPU`) is Metal-only.

---

## Credits & Upstream Projects
- **[atomsprout/vphone-windows](https://github.com/atomsprout/vphone-windows)** — Windows virtual iOS 27 runtime (`qemu-vphone`, `reims-vgpu`, `metal2vulkan`)
- **[larpcity/larp](https://github.com/larpcity/larp)** — Xbox Series compatibility runtime for GTA VI
- **[FaZeBuns/Leonida-Buns-Menu](https://github.com/FaZeBuns/Leonida-Buns-Menu)** — Leonida Buns Mod Menu

## Legal
- **No Apple firmware, no iOS disk images, no GTA VI assets, and no `.ipa` files are included in this repository.** Users supply their own legally obtained files.
- Original code in this repository is licensed under the **MIT License** (see [LICENSE](LICENSE)). Changes in upstream forks keep their respective licenses.
