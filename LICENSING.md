# Licensing — what covers what

This repository mixes original code with code that comes from GPL projects. One licence cannot cover both. Read this table before you copy a file.

| Part | Licence | Why |
|---|---|---|
| `launcher/` (Pocket-iOS.exe) | **MIT** (see [LICENSE](../LICENSE)) | Original code. It starts other programs, and links no GPL library. |
| `scripts/`, `docs/`, `README.md`, `assets/` | **MIT** | Original code and artwork. |
| `src/victory-phone/`, `src/victory-mods/`, `src/larp-gpu/` | **GPL-3.0-or-later** (see [licenses/GPL-3.0-or-later.txt](GPL-3.0-or-later.txt)) | These files are changes to LarpCity (`larpcity/larp`), which is GPL-3.0-or-later. They link into `larp.exe`, so they keep that licence. |
| `patches/reims-vgpu-shm.patch` | Licence of the patched project (GPL-2.0-or-later / LGPL-3.0-or-later, or GPL-3.0 / AGPL-3.0 for QEMU parts) | It changes `atomsprout/reims-vgpu`. |
| `bin/larp.exe` in the release zip | **GPL-3.0-or-later** | Built from `larpcity/larp` plus the Leonida Buns Menu. |
| `vphone-runtime/` in the release zip | Mixed: MIT for the shell and scripts, GPL-3.0 and AGPL-3.0 for the QEMU parts, GPL-2.0-or-later / LGPL-3.0-or-later for `reims-vgpu` and `metal2vulkan` | See `vphone-runtime/app/licenses/` in the download. |
| `bin/dlss/`, `bin/fsr/` | NVIDIA and AMD licence terms | Vendor upscaler DLLs, shipped as part of the app. |
| GTA VI files, Apple firmware, `Disk.img`, `.ipa` files | **Not distributed here** | You supply them. Do not commit them. |

## Can the whole repository be MIT?

**No.** MIT is not compatible with GPL-3.0 code. Our own tools are MIT. The parts that build into `larp.exe` must stay GPL-3.0-or-later, and a distributed `larp.exe` is GPL-3.0-or-later.

That is allowed: MIT and GPL code can sit in one repository, and the Pocket-iOS launcher is a separate program. It only starts `larp.exe` as another process.

## If you fork this

- Keep the MIT notice in the MIT files.
- Keep the GPL-3.0-or-later notice in the `src/` files, and publish your changes to them.
- Do not add game files, Apple firmware, iOS disk images, `.ipa` files, save data, or logs with personal paths.
- Do not commit `.exe`, `.dll`, `.img`, `.ipa` or `.rpf` files. `.gitignore` blocks them.

## No game or Apple content

This project contains no GTA VI code, assets, audio or save data, and no Apple firmware or iOS disk images. You must own a legal copy of the game and get the iOS firmware from Apple yourself.
