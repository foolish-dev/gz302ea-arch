# gz302ea-arch

Install every driver, firmware, userspace binary and **Armoury Crate** for the
ASUS **ROG Flow Z13 (GZ302EA)** — Ryzen AI MAX+ 395 "Strix Halo" — on **Arch
Linux + niri**. One zero-dependency Rust binary.

```
gz302ea-arch status              # audit installed vs missing (read-only)
gz302ea-arch install             # install the missing pieces
gz302ea-arch install --dry-run   # print exactly what it would run
```

## What it installs
On kernel ≥7.0 the *drivers* are already in-tree (amdgpu, cs35l41 speakers,
MT7925 Wi-Fi/BT, amdxdna NPU, UVC camera, sensors). This installs the
firmware + userspace + control software that makes them usable:

| Group | Packages | Source |
|---|---|---|
| Firmware & microcode | `amd-ucode linux-firmware sof-firmware` | repo |
| GPU / Vulkan / compute | `mesa vulkan-radeon vulkan-tools libva-utils rocm-opencl-runtime` | repo |
| NPU userspace (XDNA2) | `xrt xrt-plugin-amdxdna fastflowlm` | repo |
| Audio (PipeWire) | `pipewire{,-alsa,-pulse,-jack} wireplumber` | repo |
| Networking | `networkmanager bluez bluez-utils` | repo |
| Power & tablet sensors | `power-profiles-daemon iio-sensor-proxy` | repo |
| **Armoury Crate** | `asusctl rog-control-center` | chaotic-aur / AUR |
| niri tablet | `iio-niri` (auto-rotation), `wvkbd` (on-screen kbd) | AUR |

Plus the NPU memlock drop-in (`/etc/security/limits.d/99-amdxdna.conf`) and the
system services (`NetworkManager`, `bluetooth`, `power-profiles-daemon`).

**Gap-driven & idempotent:** only installs what's missing, never re-syncs
installed packages. **GZ302EA-guarded** — refuses to run on any other machine.
Needs `sudo` (repo/config) and an AUR helper (`yay`/`paru`); run it yourself so
the prompts work. `--dry-run` previews everything.

## Verified footguns (never do these)
`amd_iommu=off` (kills the NPU) · `amdvlk` (discontinued) · `ryzenadj` (no Strix
Halo support — use `asusctl armoury`) · blind `fwupdmgr update` (ITE keyboard
brick risk).
