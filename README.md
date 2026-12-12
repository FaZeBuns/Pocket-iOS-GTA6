<p align="center">
  <img src="assets/branding/logo.png" alt="Pocket-iOS logo" width="620" />
</p>

<h1 align="center">Pocket-iOS for GTA VI</h1>

<p align="center">
  <a href="https://github.com/FaZeBuns/Pocket-iOS-GTA6/releases/latest/download/Pocket-iOS.exe.zip">
    <img src="assets/download-button.svg" alt="Download" width="480" />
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
  <a href="docs/SETUP.md">
    <img src="https://img.shields.io/badge/Setup%20Guide-34c759?style=for-the-badge&logo=bookstack&logoColor=white" alt="Setup Guide" height="36" />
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

> **New here?** Read **[docs/SETUP.md](docs/SETUP.md)**. It takes you from a fresh download to your first in-game iPhone tap in seven short steps.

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

## What's new in v1.1.08

**Phone notifications as in-game popups, with the phone's own banner picture.**

- **The launcher follows the phone.** On PLAY it starts `scripts\ios_notifications.py --watch --shots`. The script reads the delivered notifications of every app from `/var/mobile/Library/UserNotifications` over vphoned, writes one line per new notification to `%LOCALAPPDATA%\VIctory\ios_notifications.txt`, and saves a screenshot of the phone with the banner on it.
- **The game shows the picture.** A new `victory-mods` module, `ios_notify`, hands the popup its picture. `buns-overlay` draws that picture in a box at the top of the screen, with no words of its own, for four seconds. It skips the popup while the phone is up.
- **Only the banner.** The picture is the banner card itself, with a small margin: a band across almost the full width, from just below the status bar to the bottom of the card. The box fits it inside 640 x 460 pixels. iOS cuts a banner to two lines of text, so one band holds every banner. The picture is taken in time: one pass takes about 2.2 s (a 1 s wait, the unlock call and the scan), the scan reads every section in one call inside the phone, and the capture looks twice 0.45 s apart. So the banner is caught about 2.7 s after it arrives at worst. Before this change a scan alone took four seconds, and the capture waited 1.5 s more, so the banner could be gone.
- **The phone stays unlocked.** The watcher asks the phone to unlock on every pass, so a notification always shows as a banner across the top.
- **Newer vphone emulator (0.5.31).** The whole phone app is now v0.5.31: the scripts and the emulator. The emulator is built from the v0.5.31 source with our shared memory patch. App launches are quicker, a crash writes a record, a phone that restarts comes back, and rotate now tells iOS. The update is safe to install from **Runtime**.
- **One popup per notification.** iOS rewrites a record two or three times as it is read, and a watcher left over from an earlier game start could double it. The watcher now skips the same words within 20 seconds, and a second watcher refuses to start. The launcher stops any old watcher before it starts a new one, and the game itself skips a repeated line, so one notification never gives two popups. The game also refuses a picture that is not banner-shaped, so a full screen picture cannot fill the box.
- **Notify Test app (repo only).** `scripts\notifyapp` builds a small app that posts real notifications, to test the popup. It has **Send notification now**, **Send in 10 seconds** and **Send in 60 seconds**. Build it on a jailbroken iPhone with Theos (`build.sh`), then install the IPA on the phone. `scripts\idevice.py` runs commands and copies files to that iPhone over SSH. Both are in the GitHub repo, not in the zip. To test, open Notify Test, tap **Send in 10 seconds**, then swipe up from the bottom edge to show the Home screen: iOS drops a banner while the app that sent it is on screen. The app already on the phone is the earlier build, so keep the swipe up. `build.sh` builds a new app from this source, which also asks iOS to show its banner inside the app.
- **The bundled runtime is 0.5.31, built with our patch.** The mod needs its own `qemu-system-aarch64.exe`, built from the vphone source with `patches/reims-vgpu-shm.patch` so the game can read the phone screen from shared memory. The vphone release file gives a plain QEMU without that patch, so the game shows `MISSING VPHONE FILES` and no phone picture. This release ships a QEMU built from `v0.5.31` with the patch, so it has the newer emulator fixes. To move to a newer tag, build it the same way; the steps are in **Building From Source** below.
- **A sleeping screen.** When the phone screen is off, the first picture is black. The watcher then wakes the phone and looks again, so the picture shows the notification.
- **Status.** A real run was checked on the phone: the Notify Test banner appeared, the watcher wrote `Notify Test|Ada: are you on` with a picture, and the banner crop came out as 836 x 194 pixels, the card only. The popup box with that picture was rendered and checked. The in-game popup itself is not checked by the build.

## What's new in v1.1.07

**See and remove your apps in one list.**

- **Remove app opens a list.** The window lists every app on the phone: app icon, name, bundle id and version. The list scrolls.
- **Drop an `.ipa` anywhere on the window.** The launcher copies it into `IPA\` and installs it. The copy stays, so the app installs again after a removal.
- **No false "failed" message.** Windows does not give the window the exit code of the helper it starts, so a good install looked failed. The helper now writes its code to a file, and the panel reads it.
- **No more repeat installs.** The install script now writes `.pocket_ios_installed_ipas.txt` itself, so an app you installed stops showing in the queue on the next launch. Before this, only the window wrote that line, and it could miss.
- **Icons come from your `.ipa` files.** The launcher reads the icon in each `.ipa` and caches it in `cache\icons`. Add or replace an `.ipa` and the icon follows it.
- **Pick one and press Remove.** The launcher asks first, then deletes the app and its data. The row leaves the list at once.
- **Click step 3 to see the list.** When no app is waiting, a click on step 3 opens the same list. When apps are waiting, it installs them as before.
- **No extra boot.** The list reads the phone as it is. If iOS 27 is off, the list starts it, then saves and stops it again when you close the window.

## What's new in v1.1.06

**Install and remove apps with no game running.**

- **The install panel sends the real phone folder.** Before, it sent a placeholder path, so the installer waited for a phone that never started. That is why the bar sat at `1/1` and nothing happened.
- **You see each step.** The panel shows the installer's own lines: `Starting the phone...`, `Waiting for the phone to boot... 60 s`, `Installing ...`, and the reason when an install fails.
- **A cold boot gets enough time.** The installer waits up to 15 minutes for iOS 27 to answer, instead of 2 minutes.
- **Remove app button.** The new button in the window lists your apps and removes the one you pick. It starts iOS 27 first when it is off, then saves `Disk.img` and stops it.
- **Skip rest works at once.** It also stops the install that is running.

## What's new in v1.1.05

**Your old save is back.**

- **The launcher finds your save.** It looks for `phone_arcade_save.toml` next to the exe, in the old `.bat` folders, on the Desktop, in Downloads and Documents, and in `%LOCALAPPDATA%\Pocket-iOS`. The file with the most progress wins, so high scores, coins and settings continue instead of starting again.
- **One save for every entry point.** With no save on the PC yet, the launcher and the `.bat` files share `%LOCALAPPDATA%\Pocket-iOS\phone_arcade_save.toml`.
- **The shared GTA VI story save.** The launcher now gives `larp.exe` a data folder and copies your BunsMod save (`%LOCALAPPDATA%\darner\data\7952987A`) into it on the first run, like the old `.bat` did. GTA VI no longer starts a new story.
- **The log tells you which save it used.** `pocket-ios.log` has `play: phone save=...` and `play: story data=...`.

**Reinstall and remove apps.**

- **Remove an app.** Double-click `IPA\Uninstall-IPA.bat` while Pocket-iOS runs. It shows a numbered list of your apps, and you type the number and `y`. The app and its data (worlds, saves, logins) are deleted from `Disk.img`. Or run `Uninstall-IPA.bat --name minecraft --yes`.
- **Install it again.** After a removal the app is no longer in `.pocket_ios_installed_ipas.txt`, so PLAY installs it again from the IPA folder.
- **A reinstall fixes an app that stopped opening.** Drop the same `.ipa` on the launcher window again. This replaces the app files and keeps your worlds. Minecraft opened again after this.

## What's new in v1.1.04

**You can now see the app installs.**

- **Install progress bar.** Press PLAY with waiting apps, or click step 3, and the window shows an install panel: a bar, `INSTALLING APPS 8/22`, the file name, and a **Skip rest** button.
- **No silent wait.** PLAY asks first: install now, or play and install later. Before this, the launcher installed every queued `.ipa` with no window, so it looked frozen.
- **`pocket-ios.log`** is written next to the exe. A game that closes early now shows a message with the exit code.

- **Finds your phone for you.** The launcher now reads vphone's own phone list (`%APPDATA%\vphone-windows\vm-folder.txt`), the folder of the phone that is open right now, and nearby folders. No more `MISSING` while iOS is on your screen.
- **Real Explorer folder picker.** Step 1 and step 2 open the Windows Explorer picker with a search box. It shows folders only. When you press **Select this folder**, the launcher scans that folder and two levels below it for `game_scarlett_master.exe` or `Disk.img`.
- **Case does not matter.** `disk.img`, `Disk.IMG` and mixed names all count.

- **Portrait setup window.** Four numbered steps — game folder, virtual iPhone, apps, Python — with a live status dot and a READY / MISSING word on every row. No flat panel of text boxes.
- **Animated banner and live clock.** The window plays a looping neon banner, keeps the real time in the header, and pulses the status dot. The icon and the banner are drawn by `tools/make_branding.py`.
- **New app icon.** `Pocket-iOS.exe` now carries a neon sunset iPhone icon and version info in Explorer and the taskbar.
- **Drag & drop.** Drop `.ipa` files anywhere in the window, or on `Pocket-iOS.exe`. Drop a GTA VI folder or a `Disk.img` folder and that step fills in.
- **Auto-install.** Any new `.ipa` in the `IPA\` folder installs on the next launch, once per file. Unsupported OpenGL ES 2.0 apps are named, not skipped in silence.
- **Update check and one-click update.** The launcher asks GitHub for the newest release. An amber card appears with **UPDATE NOW**, which downloads the small launcher, swaps it and restarts.
- **Runtime button.** Downloads the full 261 MB bundle to `%TEMP%`, unpacks it and copies `Pocket-iOS\*` into your folder, so a broken `bin\` is repaired.
- **Setup Guide button.** Opens [docs/SETUP.md](docs/SETUP.md), written for a first-time user.
- **Self-healing folder.** The launcher writes `scripts\install_ipa.py`, `scripts\prewarm_pocket_ios.py` and `IPA\README.txt` if they are absent.
- **Privacy check.** `python scripts/check_privacy.py` reports personal paths, secrets and forbidden assets in tracked files.
- **License clarity.** [LICENSING.md](LICENSING.md) and [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md) say which file is MIT and which is GPL-3.0-or-later.
- **Make your own art.** Prompts for Gemini and an import tool: [docs/BRANDING.md](docs/BRANDING.md).

---

## Quick Start (from zero)

1. **Download** `Pocket-iOS.exe.zip` with the green button, then extract it to a folder such as `C:\Pocket-iOS`. Keep the folders `bin\`, `vphone-runtime\`, `IPA\` and `scripts\` next to the exe.
2. **Run `Pocket-iOS.exe`.** Pick the folder that contains **`game_scarlett_master.exe`**.
3. **Make the virtual iPhone.** Click step 2 and press **...**, then **Yes**. The vphone window downloads the iOS firmware from Apple and creates your VM. Point step 2 at the folder with `Disk.img`.
4. **Add apps.** Drag decrypted `.ipa` files onto the window, or press **+ IPA**. They install on the next launch.
5. **Press `PLAY POCKET-iOS`.** In game, press **`Up Arrow`** to take out the phone, then open the **`POCKET-iOS`** icon.

Full details, controls and fixes: **[docs/SETUP.md](docs/SETUP.md)**.

### Prerequisites

| Need | Detail |
|---|---|
| Windows 10 (19041+) / 11, x64 | With a Direct3D 12 GPU (Shader Model 6.6) |
| Your own GTA VI Xbox Series files | `game_scarlett_master.exe` in the folder you pick |
| Virtual iPhone VM (`Disk.img`) | Made once by the built-in vphone VM creator |
| Python 3 on PATH | For `.ipa` installs |
| ~20 GB free space | VM, apps, shader cache |

---

## The launcher

One portrait window, four steps, no console.

| Step | What it checks | How to fill it |
|---|---|---|
| **1 GTA VI game folder** | `game_scarlett_master.exe` | Click the step, or drop the folder on the window. Auto-detected on common drives. |
| **2 Virtual iPhone (Disk.img)** | Your iOS 27 VM | Click the step, drop the folder, or press PLAY and say Yes to the VM maker |
| **3 Apps (.ipa)** | Files in `IPA\` | **+ IPA** picks files, or drop `.ipa` files on the window. Click the step to install the waiting ones with a progress bar. |
| **4 Python 3** | `python --version` | Opens python.org if it is missing |

Below the steps: **Setup Guide**, **IPA Folder**, **Runtime**, **Updates**, **Releases**, an update card, and the blue **PLAY POCKET-iOS** button.

- The status dot and the pill say how many steps are left.
- The banner is an animated GIF, embedded in the exe.
- If a newer **runtime** is out (not just the launcher), press **Runtime** after the update. A failed download never deletes a working install.
- The launcher only reads the public GitHub release list. It sends no account, token or personal data anywhere.

---

## Highlights (v1.1.x runtime)

- **100% In-Game 3D Phone Rendering:** A custom headless Vulkan presenter (`REIMS_VGPU_SHM=1`) inside `reims-vgpu` writes 60 FPS BGRA frames straight into Windows Named Shared Memory (`Local\GTA6_VPhone_FB`), and GTA VI's D3D12 phone render target (`512×1024`) composites it directly onto Jason/Lucia's 3D smartphone glass.
- **Live GTA VI → iOS 27 Camera (`F9` Photo / `F11` Video):** Streams GTA VI's real native Camera viewfinder (both Rear & Front Selfie!) into iOS 27's virtual camera (`vsock` 1338) and saves real photos & 1280×720 H.264 `.MOV` videos directly into iOS 27's **Photos.app** Camera Roll — with a synced white shutter flash (`F9`) and pulsing red recording dot (`F11`).
- **Live GTA VI → iOS 27 GPS (CoreLocation):** Tracks your player's live world position in GTA VI and warps Leonida onto real-world South Florida via a 2D Thin-Plate Spline control mesh (South Pointe Pier, Miami Beach, Haulover Cut, Bayside Marketplace, Airport, Everglades, Keys) — Apple Maps, Weather, and Safari follow you as you walk or drive! *(Optional `pocket_gps_anchors.txt` beside `larp.exe` for custom landmarks.)*
- **Mouse Scroll Wheel Pinch Zoom & `\` Free-Look Mode:** Scroll Up/Down over the 3D iPhone glass sends native 2-finger pinch zoom in/out (Apple Maps, Photos, Safari), and pressing **`\`** toggles Free-Look Mode so you can walk and look around in GTA VI with WASD + Mouse while holding up the live iPhone.
- **Duplex iOS Audio + Microphone:** Full `virtio-sound-pci` playback & mic input (`streams=2`) for iOS videos, games, and voice/camera apps.
- **Latest LarpCity v1.3.1+ & Leonida Buns Menu 0.5.6:** Built on latest `larpcity/larp` `main` (100+ upstream fixes + updated `shader-replace` shaders) and Leonida Buns Menu 0.5.6 (smooth no-clip ramps, ballistic coast, 3s-hang fix).
- **Zero-Latency Shared-Memory Input & Auto 3D Landscape Rotation:** Lock-free ring buffer (`Local\GTA6_VPhone_Input`) feeds direct mouse taps/drags, multi-touch pinch zoom, full USB HID keyboard typing (`A–Z`, `0–9`, `Space`, `Backspace`, `Enter`, punctuation), and Arrow-key game swipes straight into QEMU. Automatically rotates GTA VI's 3D smartphone 90° for landscape iOS apps.
- **Persistent iPhone Storage & Drag-and-Drop IPA Sideloading:** Runs directly off your persistent APFS `Disk.img` (cleanly flushed on exit) — drag any decrypted `.ipa` file onto `Pocket-iOS.exe`, onto the launcher window, or into `IPA\`.

---

## Architecture

```mermaid
flowchart LR
    QEMU["Headless QEMU (vphone-windows)\nREIMS_VGPU_SHM=1 • Zero Windows"] -->|"60 FPS BGRA\nLocal\\GTA6_VPhone_FB"| LARP["GTA VI (LarpCity D3D12)\n3D Phone RT 512x1024"]
    LARP -->|"Mouse Touch + USB HID Keys\nLocal\\GTA6_VPhone_Input"| QEMU
    LARP <-->|"vphoned RPC (127.0.0.1:4456)\nUnlock • Home • Orientation"| QEMU
```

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

## Included Game Section (Vice Play runtime)

The phone OS also carries a small native arcade. It is part of the runtime, not the launcher.

1. **Geometry Dash**
   - 240 Hz fixed-timestep Cube & Ship physics (jump buffering, coyote forgiveness, hold-to-auto-jump)
   - Jump Pads, mid-air Jump Orbs, Ship & Cube Portals, Gravity Flip Portals, Speed Portals, and spinning Sawblades
   - **3 handcrafted levels**: *Stereo Pulse* (Normal, 128 BPM), *Vice Sunset* (Hard, 138 BPM), and *Leonida Dash* (Insane, 148 BPM)
   - **Practice Mode** with automatic & manual glowing emerald checkpoints (`Z` / `X` / Controller `X`)
   - **4 selectable Cube skins** + BPM-synced procedural synthwave/EDM music & SFX
2. **Flappy Bird**
   - Classic gravity, flap impulse, pitch rotation, 3-frame animated wing flap, and fair pipe hitboxes
   - **3 themes**: *Classic Day*, *Vice Sunset* (GTA VI Miami), and *Miami Night*
   - **3 bird skins**: *Classic Gold*, *Vice Flamingo*, and *Cyber Cyan*
   - Scoreboard card with **Bronze (10+) / Silver (20+) / Gold (30+) / Platinum (40+)** medals & persistent high score
3. **Subway Surf** (`SS_Hacked_By_Buns` v3.65.1)
   - Authentic real IPA assets: the real **Buns app icon** and **Buns logo**, 8 characters (*Jake, Tricky, Fresh, Yutani, Frank, Ella, King, Rabbit*) and 8 boards — all unlocked
   - **Real 3D port** through a true perspective chase camera with a real depth buffer: Jake's body and head, subway cars and wagons, the low barrier, the roll-under gate, the launch ramp, station gates and standard-gauge track
   - Real gameplay: 3 railroad tracks, lane swipes, jump/roll, ramp → train-roof runs, tall trains, low wagons, roll-under arches, roadblocks, spinning 3D coins, billboarded powerup pickups, and a hoverboard under Jake while boarding
   - Hoverboards that absorb one crash, **Buns Mod Menu** with **God Mode**, **Infinite Boards**, **Jetpack Forever**, **999,999,999 Coin Jackpot**, **Speedhack**, and **Sound FX**
   - Persistent best score, distance, wallet, runs, equipped character & board, with a **RUN OVER** results card

## iPhone Duo (Night Sky black) — Replaces the In-Game Phone
- Display mode **IPHONE DUO** (Settings → 3D PHONE DISPLAY, or `ALT`/`Z`/`X` to cycle) **replaces GTA VI's real 3D phone body mesh**: the host finds the screen-glass draw and suppresses the other draws sharing its vertex buffer — the silver bezel, speaker slot and home button — so the in-hand phone is the Night Sky Duo front: thick black frame, Dynamic Island, dunes wallpaper. The native home screen gets the same frame via the home-composite shader. Log lines `phone_rt: screen draw found` / `suppressed GTA VI phone body draw` confirm it fired.

---

## Updates

- The launcher checks GitHub on every start. A newer tag shows **UPDATE POCKET-iOS NOW**.
- That button replaces only `Pocket-iOS.exe` (about 680 KB). It is fast and safe.
- **Runtime Files** fetches the full bundle (`Pocket-iOS.exe.zip`, about 261 MB) and unpacks it over this folder.
- Nothing downloads game files, Apple firmware, `Disk.img`, or `.ipa` files.

---

## Building From Source

### 1. Build Headless SHM `qemu-system-aarch64.exe` (`vphone-windows`)
```bash
git clone https://github.com/atomsprout/vphone-windows.git
cd vphone-windows
git checkout v0.5.31                       # the version this release ships
git submodule update --init --recursive    # the submodules at that tag
cd external/reims-vgpu
git apply /path/to/Pocket-iOS-GTA6/patches/reims-vgpu-shm.patch
cd ../..
# In MSYS2 CLANG64 shell with Rust on PATH (stable is enough):
rustup target add x86_64-pc-windows-gnullvm
bash build/build.sh --no-pgo
```
Copy `_work/out/qemu-release/qemu-system-aarch64.exe` into your `vphone-runtime/app/bin/` folder. The patch applies cleanly to `v0.5.31`, and that build is what this release ships. A newer tag needs the same steps and a test. The full recipe, with both Windows workarounds, is in [docs/BUILD-VPHONE.md](docs/BUILD-VPHONE.md). Two host notes: `cargo` is not on the CLANG64 path by default, so add `~/.cargo/bin` and set `USERPROFILE` before the script runs. If meson stops with `error making symbolic link` (WinError 1314), turn on **Developer Mode**, or apply `patches/qemu-no-symlinks.patch` from this repo inside `external/qemu-vphone` first: the link tree is not needed for the exe.

### 2. Build Pocket-iOS `larp.exe`
Copy the Rust files from `src/` into your LarpCity workspace. Each file replaces the file of the same name, or adds a new one:
- `src/victory-phone/` → `runtime/crates/victory-phone/src/` (`vphone_ios.rs` under `games/`)
- `src/larp-gpu/phone_overlay.rs`, `vphone_camera.rs`, `vphone_gps.rs` → `runtime/crates/larp-gpu/src/host/`
- `src/victory-mods/` (`ios_notify.rs`, `lib.rs`, `pedpool.rs`, `art.rs`, `phone_bridge.rs`) → `runtime/crates/victory-mods/src/`
- `src/buns-overlay/lib.rs` → `runtime/crates/buns-overlay/src/lib.rs`

Then build:
```powershell
cargo build --release -p larp
```

### 3. Build the launcher
```powershell
cd launcher
cargo build --release
# target\release\Pocket-iOS.exe
```

### 4. Draw the icon and banner (optional)
```powershell
python tools/make_branding.py
python tools/import_icon.py my-own-icon.png
```
Prompts for Gemini and the file specs: [docs/BRANDING.md](docs/BRANDING.md).

### 5. Check before you commit
```powershell
python scripts/check_privacy.py
python scripts/check_launcher_ps.py
cargo test --release --manifest-path launcher/Cargo.toml
```

---

## Compatibility Notes
- **Works great:** Safari (live internet over QEMU slirp), Apple Maps & Weather (live GTA VI GPS), Camera & Photos (live GTA VI `F9`/`F11` capture), Settings, AssistiveTouch, and decrypted Metal / Unity / UIKit apps & games (**Flappy Bird**, **X / Twitter**, **Minecraft**, **Subway Surfers**, **Bloons TD 6**, **Plants vs. Zombies 2**, **The Battle Cats**, **Crossy Road**, **Temple Run 2**, **Vampire Survivors**, etc.).
- **Upstream `vphone` limitations:**
  - **App Store / Apple ID / iMessage** cannot connect on virtual iOS (requires physical Secure Enclave / FairPlay hardware attestation). Use the launcher or `IPA\Install-IPA.bat` to sideload decrypted `.ipa` files.
  - **Legacy OpenGL ES 2.0-only games** (e.g., Geometry Dash, Jetpack Joyride) fail `EAGLContext` creation because Apple's paravirtualized GPU (`AppleParavirtGPU`) is Metal-only.

---

## Troubleshooting

| Symptom | Fix |
|---|---|
| PLAY looks like it does nothing | You have a queue of `.ipa` files. Update to v1.1.04 and an install bar shows the work. |
| Step 2 says MISSING but the iPhone is open | Update to v1.1.03 or later: it reads the phone folder from vphone itself. |
| `RUNTIME FILES MISSING` pill | Press **Runtime**, or extract `Pocket-iOS.exe.zip` into the same folder |
| `[ MISS ] Virtual iPhone` | Press **Set Up iOS 27 VM**, then browse to the folder with `Disk.img` |
| `[ MISS ] Python 3` | Install Python 3 and tick **Add python.exe to PATH** |
| SmartScreen warning | The launcher is unsigned. Choose **More info** → **Run anyway** |
| Update check fails | You can still play. Press **Releases Page** to update by hand |
| App installs but does not open | The app needs the App Store or hardware security. Try another app |

More fixes: [docs/SETUP.md](docs/SETUP.md).

---

## Credits & Upstream Projects
- **[atomsprout/vphone-windows](https://github.com/atomsprout/vphone-windows)** — Windows virtual iOS 27 runtime (`qemu-vphone`, `reims-vgpu`, `metal2vulkan`) — MIT for its shell and scripts
- **[larpcity/larp](https://github.com/larpcity/larp)** — Xbox Series compatibility runtime for GTA VI — GPL-3.0-or-later
- **[FaZeBuns/Leonida-Buns-Menu](https://github.com/FaZeBuns/Leonida-Buns-Menu)** — Leonida Buns Mod Menu — GPL-3.0-or-later

Full list: [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).

## Legal

- **No Apple firmware, no iOS disk images, no GTA VI assets, and no `.ipa` files are included in this repository or its downloads.** You supply your own legally obtained files.
- **Pocket-iOS tools** (`launcher/`, `scripts/`, `docs/`, artwork) are **MIT licensed** — see [LICENSE](LICENSE).
- **Runtime patches** in `src/` are **GPL-3.0-or-later**, because they link into LarpCity. A shared `larp.exe` is GPL-3.0-or-later too.
- Which file is which: **[LICENSING.md](LICENSING.md)**. Full GPL text: [licenses/GPL-3.0-or-later.txt](licenses/GPL-3.0-or-later.txt).
- **Never commit** game files, save data, `Disk.img`, Apple firmware, `.ipa` files, or logs with personal paths. Run `python scripts/check_privacy.py` first.
- **Art:** the icon, logo and banner in `assets/branding/` are original art for this project under the MIT license. The wordmark uses **Bebas Neue** (SIL Open Font License, see `tools/fonts/OFL-BebasNeue.txt`). No Apple or Rockstar artwork is used.
