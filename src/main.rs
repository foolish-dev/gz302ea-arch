//! gz302ea-arch — bring the ASUS ROG Flow Z13 (GZ302EA) up on Arch Linux + niri.
//!
//! Installs every driver / firmware / userspace binary and Armoury Crate, from
//! an adversarially-verified reference set for this exact machine (Ryzen AI MAX+
//! 395 "Strix Halo", kernel 7.0). Gap-driven and idempotent: it only installs
//! what is missing and never re-syncs already-installed packages.

use std::fs;
use std::io::Write;
use std::process::{Command, ExitCode, Stdio};

#[derive(Clone, Copy)]
enum Src {
    Repo, // official repos → pacman
    Aur,  // AUR / chaotic-aur → an AUR helper (yay/paru)
}

struct Group {
    title: &'static str,
    src: Src,
    pkgs: &'static [&'static str],
}

/// The reference stack. On kernel ≥7.0 the *drivers* (amdgpu, cs35l41 speakers,
/// mt7925 Wi-Fi/BT, amdxdna NPU, uvc camera, sensors) are already in-tree; this
/// is the firmware + userspace + control software that makes it all usable.
const GROUPS: &[Group] = &[
    Group {
        title: "Firmware & microcode",
        src: Src::Repo,
        pkgs: &["amd-ucode", "linux-firmware", "sof-firmware"],
    },
    Group {
        title: "GPU / Vulkan / compute",
        src: Src::Repo,
        pkgs: &[
            "mesa",
            "vulkan-radeon",
            "vulkan-tools",
            "libva-utils",
            "rocm-opencl-runtime",
        ],
    },
    Group {
        title: "NPU userspace (XDNA2)",
        src: Src::Repo,
        pkgs: &["xrt", "xrt-plugin-amdxdna", "fastflowlm"],
    },
    Group {
        title: "Audio (PipeWire)",
        src: Src::Repo,
        pkgs: &[
            "pipewire",
            "pipewire-alsa",
            "pipewire-pulse",
            "pipewire-jack",
            "wireplumber",
        ],
    },
    Group {
        title: "Networking",
        src: Src::Repo,
        pkgs: &["networkmanager", "bluez", "bluez-utils"],
    },
    Group {
        title: "Power & tablet sensors",
        src: Src::Repo,
        pkgs: &["power-profiles-daemon", "iio-sensor-proxy"],
    },
    Group {
        title: "Armoury Crate (ASUS control)",
        src: Src::Aur,
        pkgs: &["asusctl", "rog-control-center"],
    },
    Group {
        title: "niri tablet (rotation + on-screen keyboard)",
        src: Src::Aur,
        pkgs: &["iio-niri", "wvkbd"],
    },
];

const SERVICES: &[&str] = &["NetworkManager", "bluetooth", "power-profiles-daemon"];
const MEMLOCK_PATH: &str = "/etc/security/limits.d/99-amdxdna.conf";
const MEMLOCK_BODY: &str = "*  soft  memlock  unlimited\n*  hard  memlock  unlimited\n";

const FOOTGUNS: &str = "\nDo NOT (verified footguns for this machine):\
\n  x  amd_iommu=off / iommu=off  breaks NPU enumeration (/dev/accel disappears)\
\n  x  amdvlk                     discontinued Sep-2025; RADV is the Vulkan driver\
\n  x  ryzenadj                   no Strix Halo support; use `asusctl armoury set ppt_pl1_spl`\
\n  x  blind `fwupdmgr update`    can brick the ITE detachable-keyboard controller\
\nKernel tuning already optimal on 7.0: ttm.pages_limit gives ~20GiB GTT.";

// --- detection ---

fn silent(cmd: &mut Command) -> bool {
    cmd.stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

fn pkg_installed(p: &str) -> bool {
    silent(Command::new("pacman").args(["-Q", p]))
}

fn service_enabled(s: &str) -> bool {
    silent(Command::new("systemctl").args(["is-enabled", s]))
}

fn which(bin: &str) -> bool {
    std::env::var_os("PATH")
        .map(|path| std::env::split_paths(&path).any(|d| d.join(bin).is_file()))
        .unwrap_or(false)
}

fn aur_helper() -> Option<&'static str> {
    ["yay", "paru"].into_iter().find(|h| which(h))
}

fn model_is_gz302ea(product_name: &str) -> bool {
    product_name.contains("GZ302EA")
}

fn is_gz302ea() -> bool {
    model_is_gz302ea(&fs::read_to_string("/sys/class/dmi/id/product_name").unwrap_or_default())
}

fn missing(pkgs: &[&'static str]) -> Vec<&'static str> {
    pkgs.iter().copied().filter(|p| !pkg_installed(p)).collect()
}

// --- actions (inherit the terminal so pacman/yay/sudo prompt normally) ---

fn run(dry: bool, argv: &[&str]) -> Result<(), String> {
    println!("  $ {}", argv.join(" "));
    if dry {
        return Ok(());
    }
    let ok = Command::new(argv[0])
        .args(&argv[1..])
        .status()
        .map(|s| s.success())
        .unwrap_or(false);
    if ok {
        Ok(())
    } else {
        Err(format!("command failed: {}", argv.join(" ")))
    }
}

fn sudo_write(dry: bool, path: &str, body: &str) -> Result<(), String> {
    println!("  $ printf … | sudo tee {path}");
    if dry {
        return Ok(());
    }
    let mut child = Command::new("sudo")
        .args(["tee", path])
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .spawn()
        .map_err(|e| e.to_string())?;
    child
        .stdin
        .take()
        .unwrap()
        .write_all(body.as_bytes())
        .map_err(|e| e.to_string())?;
    if child.wait().map_err(|e| e.to_string())?.success() {
        Ok(())
    } else {
        Err(format!("sudo tee {path} failed"))
    }
}

// --- commands ---

fn cmd_status() {
    println!("gz302ea-arch — ROG Flow Z13 GZ302EA · Arch Linux + niri\n");
    let mut gaps = 0usize;
    for g in GROUPS {
        let miss = missing(g.pkgs);
        let tag = match g.src {
            Src::Repo => "repo",
            Src::Aur => "aur ",
        };
        if miss.is_empty() {
            println!("  [ok ] {tag} {:<42} all present", g.title);
        } else {
            gaps += miss.len();
            println!("  [gap] {tag} {:<42} missing: {}", g.title, miss.join(" "));
        }
    }
    let memlock = fs::metadata(MEMLOCK_PATH).is_ok();
    if memlock {
        println!("  [ok ] cfg  {:<42} present", "NPU memlock drop-in");
    } else {
        gaps += 1;
        println!("  [gap] cfg  {:<42} {MEMLOCK_PATH}", "NPU memlock drop-in");
    }
    for s in SERVICES {
        if service_enabled(s) {
            println!("  [ok ] svc  {s:<42} enabled");
        } else {
            gaps += 1;
            println!("  [gap] svc  {s:<42} not enabled");
        }
    }
    if gaps == 0 {
        println!("\nFully brought up — no gaps.");
    } else {
        println!("\n{gaps} gap(s) — run:  gz302ea-arch install");
    }
    println!("{FOOTGUNS}");
}

fn cmd_install(dry: bool) -> Result<(), String> {
    if !is_gz302ea() {
        let got = fs::read_to_string("/sys/class/dmi/id/product_name").unwrap_or_default();
        return Err(format!(
            "this installer targets the ROG Flow Z13 GZ302EA — detected {:?}, aborting",
            got.trim()
        ));
    }
    println!(
        "gz302ea-arch installer{}\n",
        if dry {
            " — dry-run, nothing runs"
        } else {
            ""
        }
    );

    let helper = aur_helper();
    for g in GROUPS {
        println!("{}:", g.title);
        let miss = missing(g.pkgs);
        if miss.is_empty() {
            println!("  all present ✓");
            continue;
        }
        match g.src {
            Src::Repo => {
                let mut argv = vec!["sudo", "pacman", "-S", "--needed"];
                argv.extend_from_slice(&miss);
                run(dry, &argv)?;
            }
            Src::Aur => match helper {
                Some(h) => {
                    let mut argv = vec![h, "-S", "--needed"];
                    argv.extend_from_slice(&miss);
                    run(dry, &argv)?;
                }
                None => println!(
                    "  ! no AUR helper (yay/paru) — install manually: {}",
                    miss.join(" ")
                ),
            },
        }
    }

    println!("NPU memlock:");
    if fs::metadata(MEMLOCK_PATH).is_ok() {
        println!("  already present ✓");
    } else {
        sudo_write(dry, MEMLOCK_PATH, MEMLOCK_BODY)?;
    }

    println!("\nServices:");
    let need: Vec<&str> = SERVICES
        .iter()
        .copied()
        .filter(|s| !service_enabled(s))
        .collect();
    if need.is_empty() {
        println!("  all enabled ✓  (asusd is D-Bus activated — no enable needed)");
    } else {
        let mut argv = vec!["sudo", "systemctl", "enable", "--now"];
        argv.extend_from_slice(&need);
        run(dry, &argv)?;
    }

    println!("{FOOTGUNS}");
    if !dry {
        println!("\nDone. Re-login so the NPU memlock limit applies, then verify:");
        println!("    xrt-smi examine        # lists the NPU");
        println!("    gz302ea-arch status    # 0 gaps");
    }
    Ok(())
}

const HELP: &str = "\
gz302ea-arch — install drivers/firmware/binaries + Armoury Crate on Arch + niri

USAGE:
    gz302ea-arch [status | install] [--dry-run]

    status              audit what's installed vs missing (default, read-only)
    install             install the missing pieces (pacman + AUR + config)
    install --dry-run   print exactly what install would run, run nothing";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let dry = args.iter().any(|a| a == "--dry-run");
    let cmd = args
        .iter()
        .find(|a| !a.starts_with("--"))
        .map(String::as_str)
        .unwrap_or("status");
    let res = match cmd {
        "status" => {
            cmd_status();
            Ok(())
        }
        "install" => cmd_install(dry),
        "help" | "-h" | "--help" => {
            println!("{HELP}");
            Ok(())
        }
        other => Err(format!("unknown command: {other}\n\n{HELP}")),
    };
    match res {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gz302ea_guard() {
        assert!(model_is_gz302ea("ROG Flow Z13 GZ302EA_GZ302EA"));
        assert!(!model_is_gz302ea("ROG Zephyrus G14 GA402"));
        assert!(!model_is_gz302ea(""));
    }

    #[test]
    fn reference_set_excludes_footgun_packages() {
        // amdvlk / ryzenadj are verified footguns — must never be installed.
        for g in GROUPS {
            for p in g.pkgs {
                assert!(
                    *p != "amdvlk" && *p != "ryzenadj",
                    "footgun package listed: {p}"
                );
            }
        }
    }

    #[test]
    fn armoury_crate_is_present_in_the_set() {
        let all: Vec<&str> = GROUPS.iter().flat_map(|g| g.pkgs.iter().copied()).collect();
        assert!(all.contains(&"asusctl"));
        assert!(all.contains(&"rog-control-center"));
    }
}
