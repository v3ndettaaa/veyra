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
                        id_like = val
                            .split_whitespace()
                            .map(|s| s.to_lowercase())
                            .collect();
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

/// Detects the active desktop shell / panel layer (e.g. Serpantinum, Noctalia, Waybar, AGS, Quickshell)
/// using fast, strictly read-only inspection of running `/proc` command lines.
fn detect_desktop_shell() -> Option<String> {
    let entries = fs::read_dir("/proc").ok()?;
    let mut found_serpantinum = false;
    let mut found_noctalia = false;
    let mut found_dms = false;
    let mut found_hyprpanel = false;
    let mut found_waybar = false;
    let mut found_ags = false;
    let mut found_quickshell = false;

    for entry in entries.flatten() {
        let fname = entry.file_name();
        let Some(pid_str) = fname.to_str() else {
            continue;
        };
        if !pid_str.bytes().all(|b| b.is_ascii_digit()) {
            continue;
        }
        let Ok(raw) = fs::read(entry.path().join("cmdline")) else {
            continue;
        };
        if raw.is_empty() {
            continue;
        }
        let cmd = String::from_utf8_lossy(&raw).to_lowercase();
        if cmd.contains("serpantinum") {
            found_serpantinum = true;
            break;
        } else if cmd.contains("noctalia") {
            found_noctalia = true;
        } else if cmd.contains("dankmaterialshell") || cmd.contains("/dms") {
            found_dms = true;
        } else if cmd.contains("hyprpanel") {
            found_hyprpanel = true;
        } else if cmd.contains("waybar") {
            found_waybar = true;
        } else if cmd.contains("/ags") || cmd.starts_with("ags\0") {
            found_ags = true;
        } else if cmd.contains("quickshell") {
            found_quickshell = true;
        }
    }

    if found_serpantinum {
        if let Some(ver) = detect_serpantinum_version() {
            return Some(format!("Serpantinum {ver}"));
        }
        return Some("Serpantinum".to_string());
    }
    if found_noctalia {
        return Some("Noctalia".to_string());
    }
    if found_dms {
        return Some("DankMaterialShell".to_string());
    }
    if found_hyprpanel {
        return Some("Hyprpanel".to_string());
    }
    if found_waybar {
        return Some("Waybar".to_string());
    }
    if found_ags {
        return Some("AGS".to_string());
    }
    if found_quickshell {
        return Some("Quickshell".to_string());
    }
    None
}

fn detect_serpantinum_version() -> Option<String> {
    let link = dirs::data_local_dir()?
        .join("serpantinum")
        .join("current");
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
    fn parses_serpantinum_version_from_symlink_target() {
        assert_eq!(
            parse_serpantinum_version_target("versions/2.7.4-1ef8f80b86c7").as_deref(),
            Some("2.7.4")
        );
        assert_eq!(parse_serpantinum_version_target("versions/dev"), None);
    }
}
