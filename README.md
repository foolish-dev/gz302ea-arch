# gz302ea-arch

Archived Arch Linux + niri package and service installer for the ASUS ROG Flow Z13 (GZ302EA).

> [!IMPORTANT]
> This repository is archived and read-only. It was an earlier Arch setup tool for the GZ302EA. It was superseded by [foolish-dev/thanatos-linux](https://github.com/foolish-dev/thanatos-linux).

`gz302ea-arch` is a single Rust binary with no crate dependencies. It runs `pacman`, an AUR helper, `systemctl` and `sudo` to install the firmware, userspace and ASUS control software the GZ302EA (Ryzen AI MAX+ 395, "Strix Halo") needs on Arch. It assumes the kernel drivers are already in-tree, as the source notes they are on kernel 7.0. It only installs what is missing.

## What it manages

| Group | Packages | Installed with |
|---|---|---|
| Firmware & microcode | `amd-ucode` `linux-firmware` `sof-firmware` | `sudo pacman -S --needed` |
| GPU / Vulkan / compute | `mesa` `vulkan-radeon` `vulkan-tools` `libva-utils` `rocm-opencl-runtime` | `sudo pacman -S --needed` |
| NPU userspace (XDNA2) | `xrt` `xrt-plugin-amdxdna` `fastflowlm` | `sudo pacman -S --needed` |
| Audio (PipeWire) | `pipewire` `pipewire-alsa` `pipewire-pulse` `pipewire-jack` `wireplumber` | `sudo pacman -S --needed` |
| Networking | `networkmanager` `bluez` `bluez-utils` | `sudo pacman -S --needed` |
| Power & tablet sensors | `power-profiles-daemon` `iio-sensor-proxy` | `sudo pacman -S --needed` |
| Armoury Crate (ASUS control) | `asusctl` `rog-control-center` | `yay` or `paru` `-S --needed` |
| niri tablet | `iio-niri` (rotation), `wvkbd` (on-screen keyboard) | `yay` or `paru` `-S --needed` |

It also manages two other things:

- **NPU memlock drop-in**: `/etc/security/limits.d/99-amdxdna.conf`, setting soft and hard `memlock` to `unlimited`. It is written only if the file is missing.
- **Services**: `NetworkManager`, `bluetooth` and `power-profiles-daemon` are enabled with `systemctl enable --now` if they are not enabled yet.

If neither `yay` nor `paru` is on `PATH`, the AUR groups are skipped and it prints the packages to install by hand.

## Build

```bash
cargo build --release
./target/release/gz302ea-arch help
```

## Usage

```bash
gz302ea-arch                     # same as: status
gz302ea-arch status              # read-only audit: [ok ] / [gap] per group, drop-in and service
gz302ea-arch install             # install what is missing
gz302ea-arch install --dry-run   # print every command install would run; run nothing
```

| Command | Effect |
|---|---|
| `status` | Default. Checks each package with `pacman -Q`, checks the memlock file, and checks each service with `systemctl is-enabled`. Reports the gap count. It does not check the machine model. |
| `install` | Reads `/sys/class/dmi/id/product_name` and aborts unless it contains `GZ302EA`. Then it fills each gap. Run it from a real terminal so the `sudo` and AUR-helper prompts work. |
| `--dry-run` | With `install`, prints the commands without running them. The model check still applies. |
| `help`, `-h` | Prints usage. `--help` is not recognised and falls through to `status`. |

After a real install, log in again so the memlock limit applies. Then check with `xrt-smi examine` and `gz302ea-arch status`.

## Things it refuses to do

Both commands print this list. A unit test asserts that `amdvlk` and `ryzenadj` are never in the package set.

- `amd_iommu=off` / `iommu=off`: breaks NPU enumeration.
- `amdvlk`: discontinued; RADV is the Vulkan driver.
- `ryzenadj`: does not support Strix Halo. The tool suggests `asusctl armoury` instead.
- Blind `fwupdmgr update`: can brick the detachable keyboard's ITE controller.

## Development

There is no CI workflow.

```bash
cargo test   # model guard, footgun exclusion, Armoury Crate packages present
```

## License

The repository has no LICENSE file.
