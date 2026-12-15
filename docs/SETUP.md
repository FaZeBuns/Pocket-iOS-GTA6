# Pocket-iOS — Setup Guide (first time)

This guide is for a new user. Follow the steps in order. You do not need Rust, Git or Visual Studio.

---

## 1. What you need

| Item | Why |
|---|---|
| Windows 10 (19041+) or Windows 11, x64 | Runs GTA VI and the virtual iPhone |
| Microsoft Visual C++ 2015–2022 runtime (x64) | Starts the GTA VI runtime (`larp.exe`). The launcher offers to install it on the first PLAY. |
| A Direct3D 12 GPU with Shader Model 6.6 | Renders GTA VI and the iOS screen |
| Your **own** GTA VI Xbox Series files (`game_scarlett_master.exe`) | The game itself |
| Python 3 | Installs `.ipa` apps. You do not install it yourself: click step 4 and press **SET UP** |
| About 20 GB free disk space | iOS 27 VM, IPAs and shader cache |
| 150 GB free on one drive (only to make the phone) | The phone maker sets up Ubuntu in WSL2 and downloads about 13.5 GB of firmware. You can remove the build environment after it to get about 60 GB back |
| Internet (first setup only) | Apple iOS firmware download and updates |

Pocket-iOS does **not** include GTA VI, Apple firmware, iOS disk images or `.ipa` files. You supply your own.

---

## 2. Download and extract

1. Download **`Pocket-iOS.exe.zip`** (about 260 MB) from [Releases](https://github.com/FaZeBuns/Pocket-iOS-GTA6/releases/latest).
2. Right-click the zip > **Extract All** > `C:\`. You get one folder, `C:\Pocket-iOS`, with `Pocket-iOS.exe` inside it.
3. Keep these folders together. `Pocket-iOS.exe` needs them:
   - `bin\` — GTA VI runtime (`larp.exe`, DirectX 12 DLLs, shaders)
   - `vphone-runtime\` — the iOS 27 machine (`qemu-system-aarch64.exe`, scripts)
   - `IPA\` — your app installer folder
   - `scripts\` — helper scripts (the launcher writes them if they are missing)

---

## 3. First launch

1. Double-click **`Pocket-iOS.exe`**.
2. The window shows a checklist. Green `[ READY ]` means that part is found.
3. In **GTA VI game folder**, use **Browse...** and pick the folder that directly contains `game_scarlett_master.exe`.
4. If the launcher finds your install by itself, the row is already filled.

---

## 4. Make the virtual iPhone (one time)

1. Click **step 2** in the launcher, then press the **SET UP** button on that row.
2. Choose **Yes**. A dialog asks for the drive and folder:
   - Pick a drive with **150 GB free**. The dialog shows the free space of every drive and starts on the drive with the most free space, for example `F:\vphone-ios27`.
   - The vphone maker opens with that folder already filled in. You can still change it there.
3. The vphone window opens. Follow it:
   - The phone needs WSL2 and **150 GB free on one drive**. It takes a few hours.
   - Let it download the iOS firmware from Apple (about 13.5 GB).
   - Create the VM.
   - Wait until the VM finishes. Close the window.
4. Back in the launcher, click **step 2** and pick the folder that contains `Disk.img`.
   - The launcher also finds a folder named `vphone-ios27` next to the exe by itself.
5. Step 2 now shows **READY**, and the status pill counts one less step.

### Move the phone to another drive

The phone is a folder that holds `Disk.img`. It can be large (60 GB or more).

1. Press **MOVE** on step 2.
2. Choose **Yes**. The launcher stops the phone first if it is running.
3. Pick the new drive and folder. The dialog checks that the folder is empty and that the drive has enough free space (the phone size plus 1 GB).
4. Press **Move here**. A progress bar shows the copy. When `Disk.img` is checked as complete, the launcher deletes the old folder and remembers the new one.
5. Press **PLAY** as usual. If you cancel the move, the phone stays where it was.

### Pick the game build

Use the **GAME BUILD** list on the launcher window:

- **LARP City** starts `bin\larp.exe` (default).
- **LARP City Neo** starts `bin\larp-neo.exe`.
- **VODKA (Voca)** starts `bin\vodka.exe`.

The launcher keeps the build you pick for the next start.

---

## 5. Add apps and games (`.ipa`)

Virtual iOS cannot sign in to the App Store. Use **decrypted `.ipa`** files that you own.

Three ways, all work:

- **Drag** one or more `.ipa` files onto the **`Pocket-iOS.exe`** file icon.
- **Drag** them onto the launcher window, then press **`PLAY POCKET-iOS`**.
- Press **`+ IPA`** on step 3 and pick the files.

Click **step 3** to install every waiting app. You get a progress bar with the app name, a counter like `8/22`, and a **Skip rest** button.

With no app waiting, a click on **step 3** shows the apps on your phone in a list you can scroll. The **Remove app** button shows the same list.

PLAY also asks before it installs waiting apps, so it never looks frozen.

The launcher boots iOS in the background, installs the app, and shuts iOS down so the change is saved to `Disk.img`.

### Reinstall or remove an app

- **Reinstall one app:** drop its `.ipa` on the launcher window again, or run `IPA\Install-IPA.bat` and pick the file. A reinstall fixes an app that stopped opening. Your worlds and saves stay.
- **Remove an app:** click **Remove app** in the launcher window, or run `IPA\Uninstall-IPA.bat`. It shows a numbered list of your apps. Type the number and press `y`. The app and its data (worlds, saves, logins) are deleted from `Disk.img`. iOS 27 starts by itself when it is off, then saves and stops again when the removal is done.
- You can also run it with a name: `Uninstall-IPA.bat --name minecraft --yes`.

---

## 6. Play

1. Press **`PLAY POCKET-iOS`** (the blue button at the bottom).
2. Wait for GTA VI to load. Headless iOS 27 boots at the same time; you see no extra window.
3. In game, press **`Up Arrow`** (or `B`, or D-Pad Up) to take out the phone.
4. Move to the **`POCKET-iOS`** icon (row 4) and press **`A`** or **`Space`**.
5. Tap and drag with the mouse on the phone glass.

### Controls

| Input | Action |
|---|---|
| `Up Arrow` / `B` / D-Pad Up | Take out / put away the phone |
| Mouse click, drag | Tap and swipe on the iOS screen |
| Mouse wheel | Pinch zoom in Maps, Photos, Safari |
| `A`–`Z`, `0`–`9`, `Space`, `Enter` | Type in iOS apps |
| Arrow keys | Swipe in games |
| `\` | Free-look mode (walk and look while you hold the phone) |
| `F9` | Take a photo into iOS Photos |
| `F11` | Record a video into iOS Photos |
| Right-click / controller X | iOS Home button |
| `Esc` / controller B | Leave Pocket-iOS |

---

## 6b. Phone notifications

- A notification on the virtual iPhone shows in game as a small box at the top of the screen, with the phone's own banner picture, for 4 seconds.
- The box stays away while you hold the phone up in the game.
- The launcher keeps the phone unlocked while the game runs, so a notification shows as a banner across the top.
- Every new notification also adds one line to `%LOCALAPPDATA%\VIctory\ios_notifications.txt`. The pictures are in `%LOCALAPPDATA%\VIctory\notifications`.
- To send a test notification, build the small app in `scripts\notifyapp` (GitHub repo) with `build.sh`, then install its `.ipa` on the phone. Open **Notify Test**, tap **Send in 10 seconds**, then swipe up from the bottom edge to show the Home screen. iOS drops a banner while the app that sent it is on screen. The in-game popup also stays away while you hold the phone up in the game.

---

## 7. Updates

- The launcher asks GitHub for the newest release on every start.
- If a newer version exists, an amber card appears with **`UPDATE NOW`**. Press it. It downloads the small launcher, swaps it and restarts.
- **`Runtime`** downloads the full 261 MB bundle to `%TEMP%` and copies it into this folder. Use it after a big runtime update, or if `bin\larp.exe` is missing.
- **`Updates`** asks GitHub again.
- **`Releases`** opens the download page in your browser.

---

## 8. Problems

| Symptom | Fix |
|---|---|
| `Pocket-iOS.exe` stops with `VCRUNTIME140.dll was not found` | You have an older launcher. Download the newest `Pocket-iOS.exe`, or install the [Visual C++ 2015–2022 Redistributable (x64)](https://aka.ms/vs/17/release/vc_redist.x64.exe) |
| GTA VI stops at once with `MSVCP140.dll` or `VCRUNTIME140.dll` missing | Install the [Visual C++ 2015–2022 Redistributable (x64)](https://aka.ms/vs/17/release/vc_redist.x64.exe). New launchers ask and install it for you |
| Step 2 says runtime missing | Press **Runtime**, or re-extract `Pocket-iOS.exe.zip` into the same folder |
| Step 2 says MISSING with no VM | Do step 4, or click step 2 to browse for `Disk.img` |
| Step 4 says MISSING | Click step 4 and press **SET UP**. The launcher installs Python 3 for you |
| The maker stops with `Windows did not raise WSL memory` | Restart Windows, then press **Start** again. The maker raises WSL memory itself. If it still stops, set `memory=12GB` under `[wsl2]` in `%USERPROFILE%\.wslconfig` and restart Windows |
| The maker asks to restart for WSL | That is normal. The maker turns WSL on itself. Restart Windows, then press **Start** again |
| The maker stops with `Windows could not turn on the new WSL by itself` | Open PowerShell as administrator, run `wsl --install --no-distribution --web-download`, restart, then press **Start** again |
| The maker stops with `virtualization is not enabled` | WSL2 needs hardware virtualization. On a real PC, turn on Intel VT-x or AMD-V in the firmware settings. A virtual machine needs nested virtualization; if the host cannot do that, use a real PC |
| Step 2 stops with `WSL step failed` | The real error is at the end of `%LOCALAPPDATA%\vphone-windows\make.log`. The `Failed to translate` lines are only warnings. Click step 2 again to resume. |
| PLAY does nothing | Wait for the install panel, or press **Skip rest**. The log is `pocket-ios.log` next to the exe. |
| App Store or Apple ID does not work | It cannot work on a virtual iPhone. Use decrypted `.ipa` files |
| App installs but will not open | Reinstall the `.ipa` (drop it on the launcher again). If it still fails, remove it with `IPA\Uninstall-IPA.bat`, then install it again |
| Need to free space on the virtual iPhone | Run `IPA\Uninstall-IPA.bat` and remove apps you do not use |
| No iOS picture on the phone | Start the game through the launcher, not through `larp.exe` alone |
| Phone icon missing in game | Update the game runtime with `Runtime Files` |
| Windows SmartScreen warns | The launcher is unsigned. Choose **More info** then **Run anyway** |
| Launcher says the VM is busy | Close GTA VI first, then install apps |

---

## 9. Where things are stored

| Path | What |
|---|---|
| `pocket-ios.config.ini` | Your folder paths and save path (made by the launcher) |
| `phone_arcade_save.toml` | Your phone game save: high scores, coins, settings. The launcher and the `.bat` files share one file |
| `data\7952987A\` | The GTA VI data folder. The first run copies your BunsMod story save here |
| `IPA\` | Your `.ipa` files (never uploaded) |
| Your VM folder | `Disk.img` = the virtual iPhone. All iOS data lives here |
| VM folder `.pocket_ios_installed_ipas.txt` | List of apps that were already installed |

Nothing leaves your PC. The launcher only reads the public GitHub release list.
