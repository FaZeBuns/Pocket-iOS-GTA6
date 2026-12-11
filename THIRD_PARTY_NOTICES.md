# Third-party notices

Pocket-iOS builds on these projects. Their licences apply to their code. See [LICENSING.md](../LICENSING.md) for what covers what in this repository.

| Project | Author | Licence | Used for |
|---|---|---|---|
| [larpcity/larp](https://github.com/larpcity/larp) | LarpCity contributors (from VIctory by Marvisak) | GPL-3.0-or-later | GTA VI runtime (`bin/larp.exe`) and the base for `src/` |
| [FaZeBuns/Leonida-Buns-Menu](https://github.com/FaZeBuns/Leonida-Buns-Menu) | FaZeBuns | GPL-3.0-or-later | Buns Mod Menu inside the runtime |
| [atomsprout/vphone-windows](https://github.com/atomsprout/vphone-windows) | Everett (atomsprout) | MIT for the shell and scripts | Virtual iPhone launcher (`vphone.ps1`, `vphoned.py`) |
| [atomsprout/qemu-vphone](https://github.com/atomsprout/qemu-vphone) → [YahiaAngelo/qemu-vphone](https://github.com/YahiaAngelo/qemu-vphone) → [ChefKissInc/QEMUAppleSilicon](https://github.com/ChefKissInc/QEMUAppleSilicon) | QEMU team, ChefKiss, YahiaAngelo, atomsprout | GPL-3.0 as a whole; ChefKiss parts AGPL-3.0; original QEMU code mostly GPL-2.0-or-later | `qemu-system-aarch64.exe` |
| [atomsprout/reims-vgpu](https://github.com/atomsprout/reims-vgpu) → [steelbrain/reims-vgpu](https://github.com/steelbrain/reims-vgpu) | steelbrain, YahiaAngelo, atomsprout | GPL-2.0-or-later or LGPL-3.0-or-later | Virtual GPU |
| [atomsprout/metal2vulkan](https://github.com/atomsprout/metal2vulkan) → [steelbrain/metal2vulkan](https://github.com/steelbrain/metal2vulkan) | steelbrain, YahiaAngelo, atomsprout | GPL-2.0-or-later or LGPL-3.0-or-later | Metal to Vulkan translation |
| [vphone-linux](https://github.com/YahiaAngelo/vphone-linux) | YahiaAngelo | MIT for its scripts | VM tooling |
| [vphone-cli](https://github.com/Lakr233/vphone-cli) | Lakr233 | See upstream | VM tooling |
| [Bebas Neue](https://github.com/dharmatype/Bebas-Neue) (`tools/fonts/`) | Dharma Type | SIL Open Font License 1.1 | Launcher and banner wordmark |
| NVIDIA DLSS (`bin/dlss/`) | NVIDIA | NVIDIA RTX SDK licence | Optional upscaling |
| AMD FidelityFX (`bin/fsr/`) | AMD | MIT-style FidelityFX licence | Optional upscaling |

Full licence texts for the bundled runtime are in `vphone-runtime/app/licenses/` in the release download, and in [licenses/](.) here.

## Not included

GTA VI, Apple firmware, iOS disk images (`Disk.img`), and `.ipa` files are **not** part of this project. You supply them. Do not upload them.
