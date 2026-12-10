# Pocket-iOS for GTA VI

Run **real virtual iOS 27** directly on **GTA VI's real 3D in-hand smartphone** — with **zero second desktop windows, zero AirPlay, and zero window-capture hacks**.

---

## Highlights

- **100% In-Game 3D Phone Rendering:** A custom headless Vulkan presenter (`REIMS_VGPU_SHM=1`) inside `reims-vgpu` writes 60 FPS BGRA frames straight into Windows Named Shared Memory (`Local\GTA6_VPhone_FB`), and GTA VI's D3D12 phone render target (`512×1024`) composites it directly onto Jason/Lucia's 3D smartphone glass.
- **Zero-Latency Shared-Memory Input:** Lock-free ring buffer (`Local\GTA6_VPhone_Input`) feeds direct mouse taps/drags, full USB HID keyboard typing (`A–Z`, `0–9`, `Enter`, `Backspace`, punctuation), and Arrow-key game swipes straight into QEMU's virtual iPhone touchscreen & keyboard.
- **Automatic 3D Landscape ↔ Portrait Rotation:** Polls iOS `display.orientation` live — whenever an iOS app rotates to landscape (`90°`/`270°`), GTA VI's real 3D smartphone smoothly rotates 90° in your character's hand and remaps mouse touch 1:1.
- **Instant Zero-Wait Launch:** `Play-Pocket-iOS.bat` pre-boots headless iOS 27, syncs the clock, enables AssistiveTouch, and unlocks to the iOS Home Screen in the background while GTA VI loads.
- **Persistent iPhone Storage:** Runs directly off your persistent APFS `Disk.img` and cleanly shuts down iOS (`vphone.cmd -Stop`) when GTA VI exits so all installed apps, saves, and settings persist across sessions.
- **Drag-and-Drop Setup & IPA Sideloading:** Drag your folders or any decrypted `.ipa` file right onto `Play-Pocket-iOS.bat` or `Install-IPA.bat`.

---

## Architecture

```mermaid
flowchart LR
    QEMU["Headless QEMU (vphone-windows)\nREIMS_VGPU_SHM=1 • Zero Windows"] -->|"60 FPS BGRA\nLocal\\GTA6_VPhone_FB"| LARP["GTA VI (LarpCity D3D12)\n3D Phone RT 512x1024"]
    LARP -->|"Mouse Touch + USB HID Keys\nLocal\\GTA6_VPhone_Input"| QEMU
    LARP <-->|"vphoned RPC (127.0.0.1:4456)\nUnlock • Home • Orientation"| QEMU
```

---

## Quick Start (Drag & Drop)

### Prerequisites
1. **GTA VI Xbox Series build** (`game_scarlett_master.exe`) + **LarpCity** (`larp.exe` built with `src/`).
2. **Virtual iOS 27 VM** built with [atomsprout/vphone-windows](https://github.com/atomsprout/vphone-windows) (your VM folder containing `Disk.img`, `nvram.bin`, `ecid`, `config.plist`) + `qemu-system-aarch64.exe` built with `patches/reims-vgpu-shm.patch`.
3. **Python 3** installed on Windows (for `vphoned.py` and `prewarm_pocket_ios.py`).

### First-Time Setup
1. **Drag and drop** your folders onto **`Play-Pocket-iOS.bat`** (or simply double-click `Play-Pocket-iOS.bat` and drag each folder into the prompt):
   - Your GTA VI folder (`game_scarlett_master.exe`)
   - Your `vphone-windows` `app` folder (`vphone.ps1`)
   - Your iOS 27 VM folder (`Disk.img`)
   - Your Pocket-iOS Larp `bin` folder (`larp.exe`)
2. Paths are saved automatically to `pocket-ios.config.ini` (gitignored).
3. Double-click **`Play-Pocket-iOS.bat`** anytime to play!

### Installing iOS Apps / Games (`.ipa`)
Drag any decrypted Metal/UIKit `.ipa` file onto **`Install-IPA.bat`** (or directly onto **`Play-Pocket-iOS.bat`**). It automatically fixes `LC_CODE_SIGNATURE` trailing-padding mismatches on a temporary copy if needed and installs the app permanently onto your virtual iPhone's `Disk.img`.

---

## In-Game Controls

| Input | Action |
|---|---|
| **Up Arrow / B / D-Pad Up** | Pull out GTA VI's 3D smartphone |
| **Hover Row 4 Col 3 (`POCKET-iOS`) + A / Space** | Open Pocket-iOS directly |
| **Mouse Click / Drag** | Tap & swipe directly on the 3D iPhone screen |
| **Keyboard (`A–Z`, `0–9`, `Enter`, `Backspace`, etc.)** | Type natively in Safari, Settings, and iOS apps |
| **Arrow Keys** | Quick directional game swipes (Subway Surfers, etc.) |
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
- `src/larp-gpu/phone_overlay.rs` → `runtime/crates/larp-gpu/src/host/phone_overlay.rs`
- `src/victory-mods/phone_bridge.rs` → `runtime/crates/victory-mods/src/phone_bridge.rs`

Then build:
```powershell
cargo build --release -p larp
```

---

## Compatibility Notes
- **Works great:** Safari (live internet over QEMU slirp), Settings, AssistiveTouch, and Metal / Unity iOS apps & games (Subway Surfers, Bloons TD 6, Plants vs. Zombies 2, The Battle Cats, Crossy Road, Temple Run 2, Vampire Survivors, etc.).
- **Upstream `vphone` limitations:**
  - **App Store / Apple ID / iMessage** cannot connect on virtual iOS (requires physical Secure Enclave / FairPlay hardware attestation). Use `Install-IPA.bat` to sideload decrypted `.ipa` files.
  - **Legacy OpenGL ES 2.0-only games** (e.g., Geometry Dash, Jetpack Joyride) fail `EAGLContext` creation because Apple's paravirtualized GPU (`AppleParavirtGPU`) is Metal-only.

---

## Legal & Credits
- **No Apple firmware, no iOS disk images, no GTA VI assets, and no `.ipa` files are included in this repository.** Users supply their own legally obtained files.
- Built on top of [atomsprout/vphone-windows](https://github.com/atomsprout/vphone-windows) (`reims-vgpu` / `metal2vulkan` / `qemu-vphone`) and **LarpCity**.
- Original code in this repository is licensed under the **MIT License** (see [LICENSE](LICENSE)).
