# Update Pocket-iOS to a new vphone-windows release

The phone maker and the phone scripts come from
[vphone-windows](https://github.com/atomsprout/vphone-windows). Pocket-iOS keeps a
small set of changes on top. This page is the checklist for the next release
(for example the 1.1.10 update). Do the steps in this order. A release is only
published after step 6 passes.

On this PC, `Desktop\UPDATE-VPHONE.bat` does steps 1 to 3 for you: it finds the
newest tag, applies the patch, and copies the files. Then it starts the game so
you can do step 5 by hand. It stops with a clear message when the patch
conflicts or the emulator source changed.

## 1. Get the new tag

```bash
cd vphone-windows
git fetch --tags
git checkout v0.5.40          # the new tag
git submodule update --init --recursive
```

Our two patches live in `Pocket-iOS-GTA6/patches`:

- `pocket-ios-vphone-app.patch` — our edits to `app/vphone.ps1`,
  `app/vphone-make.ps1` and `docs/guide/troubleshooting.md`: the WSL setup,
  the 12 GB memory repair, the clear errors, the maker popups and the maker
  window fix.
- `reims-vgpu-shm.patch` — the phone screen in `Local\GTA6_VPhone_FB`.

Apply the app patch:

```bash
git apply --3way /path/to/Pocket-iOS-GTA6/patches/pocket-ios-vphone-app.patch
```

`--3way` is important. If it reports a conflict, fix the file by hand and say
what changed in the release notes. The patch was made against 0.5.37 and still
applies to 0.5.40; a big upstream change can move the lines it touches.

## 2. Build the emulator

Follow [BUILD-VPHONE.md](BUILD-VPHONE.md). The short form, on this PC:

```bash
MSYSTEM=CLANG64 /c/msys64/usr/bin/bash.exe -lc \
  'export USERPROFILE=C:/Users/yourname; export RUSTUP_HOME=C:/Users/yourname/.rustup; \
   export PATH=/c/Users/yourname/.cargo/bin:$PATH; \
   cd /c/Users/yourname/Desktop/vphone-windows && bash build/build.sh --no-pgo'
```

Check first whether the emulator changed:

```bash
git diff --name-only v0.5.37..v0.5.40 -- external/
```

No output means the installed emulator is still correct and you can skip the
build. 0.5.38 to 0.5.40 changed no emulator source.

Apply `reims-vgpu-shm.patch` in `external/reims-vgpu` before the build. Copy
`_work/out/qemu-release/qemu-system-aarch64.exe` over
`vphone-runtime/app/bin/qemu-system-aarch64.exe` in the installed app.

## 3. Copy the app scripts

Copy the whole `app` folder from `vphone-windows` over
`Pocket-iOS\vphone-runtime\app`, except `bin\` and `VERSION`:

- `vphone.ps1`, `vphone-make.ps1`, `vphone-ctl.ps1`, `vphone-devices.ps1`,
  `vphone-transfer.ps1`, `vphone-transfer-ui.ps1`, `vphoned.py`, the `.cmd`
  files.
- Write the new tag into `vphone-runtime\app\VERSION`.

Do not copy `bin\`: it holds our emulator build.

## 4. Quick check without the game

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File scripts\Check-PhoneScreen.ps1
```

The phone must boot and the PNG must show the iOS screen. If it does not,
stop here.

## 5. In-game test (the gate)

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File scripts\Test-InGame.ps1
```

It starts the phone, starts GTA VI, presses Space and Enter for 10 seconds to
pass the account picker, waits for the world, waits up to 3 minutes for the
phone to wake (Up Arrow does nothing before that), presses Up Arrow, then
checks `Local\GTA6_VPhone_FB` and saves three pictures:

- `%TEMP%\pocket-ios-test\before-phone.png` — the game before the Up press.
- `%TEMP%\pocket-ios-test\game-with-phone.png` — the game with the phone out.
- `%TEMP%\pocket-ios-test\phone-screen.png` — the picture from the phone.

The test also checks that the right half of the game picture changed after Up
Arrow; that is the 3D phone. Open the game picture and click the POCKET-IOS
icon in the game if you want the iOS screen on the 3D phone itself.

Exit code 0 means the phone screen is live. Look at both PNGs. The in-game
phone must show the iOS screen. A black or frozen screen is a fail, even when
the script exits 0.

Stop the game and the phone when the run is done. The script does it unless you
pass `-KeepRunning`.

## 6. Bump the version and publish

Only after step 5 passes:

1. `launcher/src/main.rs`: `const VERSION: &str = "1.1.10";`
2. `launcher/Cargo.toml`: `version = "1.1.10"`.
3. Build: `cargo build --release --manifest-path launcher/Cargo.toml`.
4. Update `vphone-runtime\app\VERSION` and the docs that name the old version
   (`README.md`, `docs/BUILD-VPHONE.md`).
5. Rebuild the bundle with `python scripts/make_release_zip.py <app folder>`.
6. Commit, push, and create the release `v1.1.10` with `Pocket-iOS.exe.zip` and
   `Pocket-iOS-Launcher.exe`. Use the release notes as a base and add what
   changed in the new vphone tag.

## Fixes to keep

These are ours, not upstream. Keep them in the patch:

- WSL install with a permission prompt, and `NEEDS-RESTART` when Windows needs
  the restart. `wsl --install --no-distribution` can report success and do
  nothing until the restart.
- `.wslconfig` `memory=12GB` when WSL has less than 10 GB.
- Clear failed-step text, not "Failed to translate".
- The maker window loads Windows Forms before it opens (`Show-MakePhone`).
- The maker close button stops the maker before it goes away.
