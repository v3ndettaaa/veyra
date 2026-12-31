use crate::exec::which;
use serde::{Deserialize, Serialize};
use std::env;
use std::fs;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SessionType {
    Wayland,
    X11,
    Unknown,
}

impl SessionType {
    pub fn label(self) -> &'static str {
        match self {
            Self::Wayland => "Wayland",
            Self::X11 => "X11",
            Self::Unknown => "Unknown",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DistroInfo {
    pub name: String,
    pub pretty_name: String,
    pub id: String,
    pub id_like: Vec<String>,
    pub version_id: Option<String>,
    pub kernel: String,
    pub hostname: String,
    pub arch: String,
    pub desktop: String,
    #[serde(default)]
    pub desktop_shell: Option<String>,
    pub session: SessionType,
}

impl DistroInfo {
    pub fn detect() -> Self {
        let os_release = fs::read_to_string("/etc/os-release").unwrap_or_default();
        Self::from_os_release(&os_release)
    }

    pub fn from_os_release(content: &str) -> Self {
        let mut name = String::from("Linux");
        let mut pretty_name = String::from("Linux");
        let mut id = String::from("linux");
        let mut id_like = Vec::new();
        let mut version_id = None;

        for line in content.lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            if let Some((k, v)) = line.split_once('=') {
                let val = v.trim().trim_matches('"').trim_matches('\'').to_string();
                match k {
                    "NAME" => name = val,
                    "PRETTY_NAME" => pretty_name = val,
                    "ID" => id = val.to_lowercase(),
                    "ID_LIKE" => {
                        id_like = val.split_whitespace().map(|s| s.to_lowercase()).collect();
                    }
                    "VERSION_ID" if !val.is_empty() => version_id = Some(val),
                    _ => {}
                }
            }
        }

        let kernel = fs::read_to_string("/proc/sys/kernel/osrelease")
            .map(|s| s.trim().to_string())
            .unwrap_or_else(|_| "unknown".to_string());

        let hostname = fs::read_to_string("/etc/hostname")
            .or_else(|_| fs::read_to_string("/proc/sys/kernel/hostname"))
            .map(|s| s.trim().to_string())
            .unwrap_or_else(|_| "localhost".to_string());

        let desktop = env::var("XDG_CURRENT_DESKTOP")
            .or_else(|_| env::var("DESKTOP_SESSION"))
            .unwrap_or_else(|_| "Linux Desktop".to_string());

        let session = match env::var("XDG_SESSION_TYPE")
            .unwrap_or_default()
            .to_lowercase()
            .as_str()
        {
            "wayland" => SessionType::Wayland,
            "x11" => SessionType::X11,
            _ => {
                if env::var_os("WAYLAND_DISPLAY").is_some() {
                    SessionType::Wayland
                } else if env::var_os("DISPLAY").is_some() {
                    SessionType::X11
                } else {
                    SessionType::Unknown
                }
            }
        };

        Self {
            name,
            pretty_name,
            id,
            id_like,
            version_id,
            kernel,
            hostname,
            arch: std::env::consts::ARCH.to_string(),
            desktop,
            desktop_shell: detect_desktop_shell(),
            session,
        }
    }

    pub fn is_arch_family(&self) -> bool {
        self.id == "arch"
            || self.id == "cachyos"
            || self.id == "endeavouros"
            || self.id == "manjaro"
            || self.id_like.iter().any(|s| s == "arch")
    }
}

pub fn hyprland_session() -> bool {
    env::var_os("HYPRLAND_INSTANCE_SIGNATURE").is_some_and(|s| !s.is_empty())
        || [
            "XDG_CURRENT_DESKTOP",
            "XDG_SESSION_DESKTOP",
            "DESKTOP_SESSION",
        ]
        .iter()
        .any(|k| env::var(k).is_ok_and(|s| is_hyprland_desktop(&s)))
}

fn is_hyprland_desktop(value: &str) -> bool {
    value.split(':').any(|name| {
        matches!(
            name.trim().to_ascii_lowercase().as_str(),
            "hyprland" | "hyprland-uwsm" | "hyprland-uwsm.desktop" | "hyprland.desktop"
        )
    })
}

pub fn shell_name(args: &[&str]) -> Option<&'static str> {
    let executable = std::path::Path::new(args.first()?)
        .file_name()?
        .to_str()?
        .to_ascii_lowercase();
    let direct = match executable.as_str() {
        "serpantinumd" if args.get(1) == Some(&"start") => "Serpantinum",
        "serpantinum" | "serpantinum-shell" => "Serpantinum",
        "caelestia-shell" => "Caelestia",
        "noctalia" | "noctalia-shell" => "Noctalia",
        "dms" | "dankmaterialshell" => "DankMaterialShell",
        "hyprpanel" => "HyprPanel",
        "waybar" => "Waybar",
        "ags" => "AGS",
        "eww" => "Eww",
        "quickshell" | "quickshell-debug" | "qs" => "Quickshell",
        "gjs" | "gjs-console" | "python3" | "bash" | "sh" => "",
        _ => return None,
    };
    if !matches!(direct, "Quickshell" | "") {
        return Some(direct);
    }
    let mut paths = vec![args[0]];
    if direct.is_empty() {
        if let Some(script) = args.get(1).filter(|s| !s.starts_with('-')) {
            paths.push(script);
        }
    } else {
        let config = args
            .windows(2)
            .find_map(|pair| match pair[0] {
                "-c" | "--config" => Some((true, pair[1])),
                "-p" | "--path" => Some((false, pair[1])),
                _ => None,
            })
            .or_else(|| {
                args.iter().find_map(|arg| {
                    arg.strip_prefix("--config=")
                        .map(|v| (true, v))
                        .or_else(|| arg.strip_prefix("--path=").map(|v| (false, v)))
                })
            });
        let mut path = dirs::config_dir().map(|d| d.join("quickshell"));
        if let Some((named, value)) = config {
            paths.push(value);
            path = if named {
                path.map(|d| d.join(value))
            } else {
                Some(std::path::PathBuf::from(value))
            };
        }
        if let Some(mut file) = path.filter(|p| p.is_absolute()) {
            if file.is_dir() {
                file.push("shell.qml");
            }
            if let Ok(target) = fs::canonicalize(file)
                && let Some(name) = named_config(&target.to_string_lossy())
            {
                return Some(name);
            }
        }
    }
    paths
        .into_iter()
        .find_map(named_config)
        .or((!direct.is_empty()).then_some(direct))
}
fn named_config(path: &str) -> Option<&'static str> {
    path.split(['/', '=']).find_map(|part| {
        match part
            .to_ascii_lowercase()
            .trim_end_matches(".qml")
            .trim_end_matches(".sh")
        {
            "serpantinum" | "serpantinum-shell" => Some("Serpantinum"),
            "noctalia" | "noctalia-shell" => Some("Noctalia"),
            "dankmaterialshell" | "dms" => Some("DankMaterialShell"),
            "caelestia" | "caelestia-shell" => Some("Caelestia"),
            "ii" | "illogical-impulse" => Some("Illogical Impulse"),
            "hyprpanel" => Some("HyprPanel"),
            _ => None,
        }
    })
}

#[derive(Default)]
pub struct DesktopShells {
    names: std::collections::BTreeSet<&'static str>,
    pub serpantinum_pids: Vec<u32>,
    pub quickshell_running: bool,
}

fn same_session(vars: &str, local: &[(&str, String)]) -> bool {
    let mut display_match = false;
    for (key, expected) in local {
        if let Some((_, value)) = vars
            .split('\0')
            .filter_map(|v| v.split_once('='))
            .find(|(k, _)| k == key)
        {
            if value != expected {
                return false;
            }
            display_match |= matches!(*key, "HYPRLAND_INSTANCE_SIGNATURE" | "WAYLAND_DISPLAY");
        }
    }
    display_match
        || !local
            .iter()
            .any(|(k, _)| matches!(*k, "HYPRLAND_INSTANCE_SIGNATURE" | "WAYLAND_DISPLAY"))
}

pub fn desktop_shells() -> Option<DesktopShells> {
    use std::os::unix::fs::MetadataExt;
    let uid = fs::metadata("/proc/self").ok()?.uid();
    let mut shells = DesktopShells::default();
    let local: Vec<_> = [
        "HYPRLAND_INSTANCE_SIGNATURE",
        "WAYLAND_DISPLAY",
        "XDG_SESSION_ID",
    ]
    .into_iter()
    .filter_map(|k| Some((k, env::var(k).ok().filter(|s| !s.is_empty())?)))
    .collect();
    for proc in fs::read_dir("/proc").ok()?.flatten() {
        if !proc
            .file_name()
            .as_encoded_bytes()
            .iter()
            .all(u8::is_ascii_digit)
            || !proc.metadata().is_ok_and(|m| m.uid() == uid)
        {
            continue;
        }
        let Ok(raw) = fs::read(proc.path().join("cmdline")) else {
            continue;
        };
        let cmd = String::from_utf8_lossy(&raw);
        let args: Vec<_> = cmd.split_terminator('\0').collect();
        let Some(name) = shell_name(&args) else {
            continue;
        };
        let quickshell = std::path::Path::new(args[0])
            .file_name()
            .and_then(|s| s.to_str())
            .is_some_and(|s| matches!(s, "quickshell" | "quickshell-debug" | "qs"));
        if quickshell
            && args
                .iter()
                .any(|s| matches!(*s, "ipc" | "msg" | "list" | "log" | "kill"))
        {
            continue;
        }
        // A matching config on disk or a panel on another display cannot own this session.
        let Ok(data) = fs::read(proc.path().join("environ")) else {
            continue;
        };
        if !same_session(&String::from_utf8_lossy(&data), &local) {
            continue;
        }
        shells.quickshell_running |= quickshell;
        if quickshell
            && name == "Serpantinum"
            && local.iter().any(|(k, _)| *k == "WAYLAND_DISPLAY")
            && let Ok(pid) = proc.file_name().to_string_lossy().parse()
        {
            shells.serpantinum_pids.push(pid);
        }
        shells.names.insert(name);
    }
    Some(shells)
}

pub fn detect_desktop_shell() -> Option<String> {
    let names = desktop_shells()?.names;
    if names.contains("Serpantinum") {
        return Some(
            detect_serpantinum_version()
                .map_or_else(|| "Serpantinum".into(), |v| format!("Serpantinum {v}")),
        );
    }
    [
        "Noctalia",
        "DankMaterialShell",
        "Caelestia",
        "Illogical Impulse",
        "HyprPanel",
        "Waybar",
        "AGS",
        "Eww",
        "Quickshell",
    ]
    .into_iter()
    .find(|name| names.contains(name))
    .map(str::to_owned)
}

fn detect_serpantinum_version() -> Option<String> {
    let link = dirs::data_local_dir()?.join("serpantinum").join("current");
    let target = fs::read_link(link).ok()?;
    parse_serpantinum_version_target(&target.to_string_lossy())
}

pub fn parse_serpantinum_version_target(target: &str) -> Option<String> {
    let base = target.rsplit('/').next()?;
    let ver = base.split('-').next()?.trim();
    if ver.chars().next().is_some_and(|c| c.is_ascii_digit()) {
        Some(ver.to_string())
    } else {
        None
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SystemCapabilities {
    pub pacman: bool,
    pub paru: bool,
    pub yay: bool,
    pub checkupdates: bool,
    pub apt: bool,
    pub dpkg: bool,
    pub dnf: bool,
    pub rpm: bool,
    pub zypper: bool,
    pub flatpak: bool,
    pub snap: bool,
    pub nix: bool,
    pub systemctl: bool,
    pub nmcli: bool,
    pub bluetoothctl: bool,
    pub wpctl: bool,
    pub pactl: bool,
    pub brightnessctl: bool,
    pub upower: bool,
    pub sensors: bool,
    pub pkexec: bool,
    pub fuse2: bool,
    pub fuse3: bool,
    pub unsquashfs: bool,
    pub bwrap: bool,
    pub firejail: bool,
    pub zsync2: bool,
    pub appimageupdatetool: bool,
    pub update_desktop_database: bool,
    pub hyprctl: bool,
}

impl SystemCapabilities {
    pub fn probe() -> Self {
        Self {
            pacman: which("pacman").is_some(),
            paru: which("paru").is_some(),
            yay: which("yay").is_some(),
            checkupdates: which("checkupdates").is_some(),
            apt: which("apt").is_some() || which("apt-get").is_some(),
            dpkg: which("dpkg-query").is_some(),
            dnf: which("dnf").is_some(),
            rpm: which("rpm").is_some(),
            zypper: which("zypper").is_some(),
            flatpak: which("flatpak").is_some(),
            snap: which("snap").is_some(),
            nix: which("nix").is_some(),
            systemctl: which("systemctl").is_some(),
            nmcli: which("nmcli").is_some(),
            bluetoothctl: which("bluetoothctl").is_some(),
            wpctl: which("wpctl").is_some(),
            pactl: which("pactl").is_some(),
            brightnessctl: which("brightnessctl").is_some(),
            upower: which("upower").is_some(),
            sensors: which("sensors").is_some(),
            pkexec: which("pkexec").is_some(),
            fuse2: which("fusermount").is_some(),
            fuse3: which("fusermount3").is_some(),
            unsquashfs: which("unsquashfs").is_some(),
            bwrap: which("bwrap").is_some(),
            firejail: which("firejail").is_some(),
            zsync2: which("zsync2").is_some(),
            appimageupdatetool: which("appimageupdatetool").is_some(),
            update_desktop_database: which("update-desktop-database").is_some(),
            hyprctl: which("hyprctl").is_some(),
        }
    }

    pub fn aur_helper(&self) -> Option<&'static str> {
        if self.paru {
            Some("paru")
        } else if self.yay {
            Some("yay")
        } else {
            None
        }
    }

    pub fn active_package_backends(&self) -> Vec<&'static str> {
        let mut list = Vec::new();
        if self.pacman {
            list.push("Pacman");
        }
        if self.paru || self.yay {
            list.push("AUR");
        }
        if self.apt || self.dpkg {
            list.push("APT");
        }
        if self.dnf {
            list.push("DNF");
        }
        if self.zypper {
            list.push("Zypper");
        }
        if self.flatpak {
            list.push("Flatpak");
        }
        if self.snap {
            list.push("Snap");
        }
        list.push("AppImage");
        list
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_arch_os_release() {
        let sample = r#"
NAME="Arch Linux"
PRETTY_NAME="Arch Linux"
ID=arch
BUILD_ID=rolling
"#;
        let info = DistroInfo::from_os_release(sample);
        assert_eq!(info.id, "arch");
        assert_eq!(info.pretty_name, "Arch Linux");
        assert!(info.is_arch_family());
    }

    #[test]
    fn parses_ubuntu_os_release() {
        let sample = r#"
NAME="Ubuntu"
PRETTY_NAME="Ubuntu 24.04.1 LTS"
ID=ubuntu
ID_LIKE=debian
VERSION_ID="24.04"
"#;
        let info = DistroInfo::from_os_release(sample);
        assert_eq!(info.id, "ubuntu");
        assert_eq!(info.id_like, vec!["debian"]);
        assert_eq!(info.version_id.as_deref(), Some("24.04"));
        assert!(!info.is_arch_family());
    }

    #[test]
    fn identifies_uwsm_and_isolates_running_displays() {
        assert!(is_hyprland_desktop("other:Hyprland"));
        assert!(is_hyprland_desktop("hyprland-uwsm"));
        assert!(!is_hyprland_desktop("not-hyprland"));
        let vars = [
            ("WAYLAND_DISPLAY", "wayland-1".into()),
            ("HYPRLAND_INSTANCE_SIGNATURE", "here".into()),
        ];
        assert!(same_session("WAYLAND_DISPLAY=wayland-1\0", &vars));
        assert!(!same_session("WAYLAND_DISPLAY=wayland-2\0", &vars));
        assert!(!same_session(
            "WAYLAND_DISPLAY=wayland-1\0HYPRLAND_INSTANCE_SIGNATURE=other",
            &vars
        ));
        assert!(!same_session("", &vars));
    }

    #[test]
    fn shell_processes_are_not_window_titles() {
        assert_eq!(
            shell_name(&["/usr/bin/qs", "-c", "serpantinum"]),
            Some("Serpantinum")
        );
        assert_eq!(
            shell_name(&["quickshell", "-p", "/some/noctalia-shell/shell.qml"]),
            Some("Noctalia")
        );
        assert_eq!(shell_name(&["vim", "/home/me/serpantinum/shell.qml"]), None);
        assert_eq!(shell_name(&["sh", "-c", "launch waybar"]), None);
    }
    #[test]
    fn follows_explicit_quickshell_links() {
        assert_eq!(
            shell_name(&["qs", "--config=serpantinum"]),
            Some("Serpantinum")
        );
        assert_eq!(
            shell_name(&["qs", "-p", "/opt/shells/ii/shell.qml"]),
            Some("Illogical Impulse")
        );
        assert_eq!(
            shell_name(&["qs", "--config", "noctalia-shell"]),
            Some("Noctalia")
        );
        assert_eq!(
            shell_name(&["qs", "-c", "custom", "--log", "serpantinum"]),
            Some("Quickshell")
        );
    }

    #[test]
    fn parses_serpantinum_version_from_symlink_target() {
        assert_eq!(
            parse_serpantinum_version_target("versions/2.7.4-1ef8f80b86c7").as_deref(),
            Some("2.7.4")
        );
        assert_eq!(parse_serpantinum_version_target("versions/dev"), None);
    }
}
