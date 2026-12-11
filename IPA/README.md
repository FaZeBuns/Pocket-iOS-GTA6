# Installing Custom `.ipa` Apps & Games in Pocket-iOS

Because virtual iOS (`vphone`) cannot sign into Apple's App Store, you install apps and games using **decrypted `.ipa` files**. Every installed app is saved permanently onto your virtual iPhone's `Disk.img`.

---

## Method 1 — Drag & Drop Anytime (Easiest)
1. Grab any decrypted `.ipa` file.
2. **Drag and drop** one or more `.ipa` files onto the **Pocket-iOS launcher window**, onto **`Pocket-iOS.exe`**, or onto **`Install-IPA.bat`** (in this folder).
   - On the launcher window, drop the files, then press **`Install .IPA...`** (or **`SETUP + PLAY`**) and they install in order.
3. The installer will:
   - Automatically boot headless iOS 27 if GTA VI isn't running (or install live if GTA VI is already open).
   - Automatically fix `LC_CODE_SIGNATURE` Mach-O padding issues on a temporary copy if needed (your original `.ipa` is never modified).
   - Automatically apply verified iOS 27 fixes for bundled games (e.g., Battle Cats `SIGBUS` patch, PvZ2 `99.9.9` update-popup bypass).
   - Cleanly flush all changes to `Disk.img` so the app appears on your iOS 27 Home Screen permanently.

---

## Method 2 — Drop into `IPA\` Folder (Auto-Install on Launch)
Drop any decrypted `.ipa` files directly into this **`IPA\`** folder anytime. On **every launch**, `Pocket-iOS.exe` automatically checks `IPA\` and installs any newly added `.ipa` files onto your `Disk.img` (tracking already-installed files so it never repeats them on future launches).

---

## Compatibility Tips
- **Tested & working great (decrypted IPAs):**
  - **Apps:** X (Twitter), Safari, Apple Maps (live GTA VI GPS), Camera & Photos (`F9`/`F11`).
  - **Games:** Flappy Bird (64-bit arm64), Minecraft, Subway Surfers, Bloons TD 6 (auto 3D Landscape), Plants vs. Zombies 2 (99.9.9 update-popup bypass), The Battle Cats (auto SIGBUS fix), Crossy Road, Temple Run 2, Vampire Survivors.
- **Won't run on `vphone`:**
  - **Encrypted App Store IPAs** (must be decrypted `.ipa` files).
  - **Legacy OpenGL ES 2.0-only games** (e.g., Geometry Dash, Jetpack Joyride) — Apple's virtualized `AppleParavirtGPU` only exposes Metal, not OpenGL ES.
  - **Apps requiring hardware Secure Enclave / anti-tamper attestation** (e.g., Roblox, Fortnite, Discord).
