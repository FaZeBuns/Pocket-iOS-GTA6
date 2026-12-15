# Build the patched vphone emulator

Pocket-iOS needs its own `qemu-system-aarch64.exe`. The vphone release file is a
plain emulator, and the game shows `MISSING VPHONE FILES` with it. This page is
the exact recipe used for the 1.1.10, 1.1.11 and 1.1.12 builds (emulator source v0.5.37, app files
v0.5.40), made on Windows 11 with
MSYS2. It is a `--no-pgo` build, so it is a little slower than the release file.

## What you need

- Git, Python 3, and MSYS2 with the **CLANG64** environment.
- Rust (stable is enough) with the `x86_64-pc-windows-gnullvm` target:
  `rustup target add x86_64-pc-windows-gnullvm`
- About 8 GB of free disk and 20 to 30 minutes.
- A Vulkan driver on the PC. No Vulkan SDK is needed: `ash` loads the DLL at run time.

## Steps

```bash
git clone --depth 1 --branch v0.5.40 https://github.com/atomsprout/vphone-windows.git
cd vphone-windows
git submodule update --init --depth 1

# 1. The patch that lets the game read the phone screen from shared memory.
cd external/reims-vgpu
git apply --3way /path/to/Pocket-iOS-GTA6/patches/reims-vgpu-shm.patch
cd ../..

# 2. Optional: only if Windows has Developer Mode off (see below).
cd external/qemu-vphone
git apply /path/to/Pocket-iOS-GTA6/patches/qemu-no-symlinks.patch
cd ../..
```

Open **MSYS2 CLANG64** and run the build. `cargo` is not on the CLANG64 path
by default, and a login shell may drop `USERPROFILE`, so set both first:

```bash
export USERPROFILE="C:/Users/yourname"
export RUSTUP_HOME="C:/Users/yourname/.rustup"
export PATH="/c/Users/yourname/.cargo/bin:$PATH"
bash build/build.sh --no-pgo
```

`--no-pgo` builds without the profile-guided step. It is a little slower than
the upstream release but needs no profile file. Leave it out to use the profile
that comes in the source tree.

The result:

```
_work/out/qemu-release/qemu-system-aarch64.exe
```

Copy it over `vphone-runtime/app/bin/qemu-system-aarch64.exe` in Pocket-iOS.

## Two Windows problems, and their fixes

1. **`Required tool missing: cargo`.** The script sets its own PATH. Add
   `~/.cargo/bin` and set `USERPROFILE` as shown above, or it cannot find
   cargo or the Rust toolchains.
2. **`error making symbolic link` / WinError 1314.** QEMU's
   `scripts/symlink-install-tree.py` makes a tree of soft links after
   configure, and Windows refuses soft links without Developer Mode. The tree
   is not needed for the exe. Apply `patches/qemu-no-symlinks.patch`, or turn on
   **Developer Mode** in Windows Settings.

## Check the build

Start the phone from `vphone-runtime/app` with `REIMS_VGPU_SHM=1`, as the
launcher does. Then:

- The shared memory `Local\GTA6_VPhone_FB` exists and its header starts with
  `FHPV`, with the phone size (430 x 932).
- `python scripts/ios_notifications.py --vphone-app <app> --list` prints the
  phone's notifications.
- A screenshot from `screen.screenshot` shows the Home Screen.

If those three pass, the emulator and the control service are good.

## Notes

- The app folder in 1.1.10, 1.1.11 and 1.1.12 is the v0.5.40 release set, with only this emulator
  replaced. The emulator comes from the v0.5.37 source because v0.5.38 to
  v0.5.40 changed no emulator code. `vphone-runtime/app/POCKET-PATCH.txt` says
  so inside the bundle.
- At v0.5.37 and v0.5.40 the patch applies with `git apply --3way`; plain
  `git apply` stops because the window's swapchain code moved in 0.5.36.
- Keep the old emulator when you test a new build. To roll back, put the old
  `qemu-system-aarch64.exe` back and stop and start the phone.
