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
}
