use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use veyra_core::{run_capture, which};

// ---------- Firewall (UFW / Firewalld) ----------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum FirewallBackend {
    Ufw,
    Firewalld,
    None,
}

impl FirewallBackend {
    pub fn label(self) -> &'static str {
        match self {
            Self::Ufw => "UFW",
            Self::Firewalld => "Firewalld",
            Self::None => "Not installed",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FirewallSnapshot {
    pub backend: FirewallBackend,
    pub active: bool,
    pub summary: String,
    pub rules: Vec<String>,
}

impl Default for FirewallSnapshot {
    fn default() -> Self {
        Self {
            backend: FirewallBackend::None,
            active: false,
            summary: "Not installed".into(),
            rules: Vec::new(),
        }
    }
}

pub fn load_firewall_snapshot() -> FirewallSnapshot {
    if which("ufw").is_some() {
        let active = run_capture("systemctl", &["is-active", "ufw"])
            .ok()
            .is_some_and(|o| o.stdout.trim() == "active");
        let summary = if active {
            "UFW firewall is active".to_string()
        } else {
            "UFW is installed (currently inactive)".to_string()
        };
        return FirewallSnapshot {
            backend: FirewallBackend::Ufw,
            active,
            summary,
            rules: Vec::new(),
        };
    }

    if which("firewall-cmd").is_some() {
        let active = run_capture("systemctl", &["is-active", "firewalld"])
            .ok()
            .is_some_and(|o| o.stdout.trim() == "active");
        let mut rules = Vec::new();
        if active
            && let Ok(out) = run_capture("firewall-cmd", &["--list-services"])
            && out.success()
        {
            rules = out
                .stdout
                .split_whitespace()
                .map(|s| format!("Service allowed: {s}"))
                .collect();
        }
        return FirewallSnapshot {
            backend: FirewallBackend::Firewalld,
            active,
            summary: if active {
                "Firewalld is active".into()
            } else {
                "Firewalld is installed (currently inactive)".into()
            },
            rules,
        };
    }

    FirewallSnapshot::default()
}

pub fn set_firewall_enabled(backend: FirewallBackend, enable: bool) -> Result<String> {
    match backend {
        FirewallBackend::Ufw => {
            let arg = if enable { "enable" } else { "disable" };
            let out = run_capture("pkexec", &["ufw", "--force", arg])?;
            if !out.success() {
                bail!("{}", err_line(&out.stderr, &out.stdout));
            }
            if enable {
                let _ = run_capture("pkexec", &["systemctl", "enable", "--now", "ufw"]);
            }
            Ok(format!(
                "UFW firewall {}",
                if enable { "enabled" } else { "disabled" }
            ))
        }
        FirewallBackend::Firewalld => {
            let args = if enable {
                &["systemctl", "enable", "--now", "firewalld"][..]
            } else {
                &["systemctl", "disable", "--now", "firewalld"][..]
            };
            let out = run_capture("pkexec", args)?;
            if !out.success() {
                bail!("{}", err_line(&out.stderr, &out.stdout));
            }
            Ok(format!(
                "Firewalld {}",
                if enable { "enabled" } else { "disabled" }
            ))
        }
        FirewallBackend::None => bail!("No firewall tool installed"),
    }
}

// ---------- Saved Wi-Fi Profiles (NetworkManager) ----------

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SavedWifiProfile {
    pub name: String,
    pub autoconnect: bool,
    pub active: bool,
}

pub fn load_saved_wifi_profiles() -> Vec<SavedWifiProfile> {
    let Ok(out) = run_capture(
        "nmcli",
        &["-t", "-f", "NAME,TYPE,AUTOCONNECT,ACTIVE", "connection", "show"],
    ) else {
        return Vec::new();
    };
    if !out.success() {
        return Vec::new();
    }
    parse_saved_wifi_nmcli(&out.stdout)
}

pub fn parse_saved_wifi_nmcli(stdout: &str) -> Vec<SavedWifiProfile> {
    let mut profiles = Vec::new();
    for line in stdout.lines() {
        let parts: Vec<&str> = line.split(':').collect();
        if parts.len() < 4 {
            continue;
        }
        let kind = parts[parts.len() - 3];
        if kind != "802-11-wireless" {
            continue;
        }
        let autoconnect = parts[parts.len() - 2] == "yes";
        let active = parts[parts.len() - 1] == "yes";
        let name = parts[..parts.len() - 3].join(":");
        if !name.is_empty() {
            profiles.push(SavedWifiProfile {
                name,
                autoconnect,
                active,
            });
        }
    }
    profiles.sort_by(|a, b| {
        b.active
            .cmp(&a.active)
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });
    profiles
}

pub fn set_wifi_autoconnect(name: &str, autoconnect: bool) -> Result<String> {
    let val = if autoconnect { "yes" } else { "no" };
    let out = run_capture(
        "nmcli",
        &["connection", "modify", name, "connection.autoconnect", val],
    )?;
    if !out.success() {
        bail!("{}", err_line(&out.stderr, &out.stdout));
    }
    Ok(format!(
        "Auto-connect {} for {name}",
        if autoconnect { "enabled" } else { "disabled" }
    ))
}

pub fn read_saved_wifi_password(name: &str) -> Result<String> {
    let out = run_capture(
        "nmcli",
        &[
            "-s",
            "-g",
            "802-11-wireless-security.psk",
            "connection",
            "show",
            name,
        ],
    )?;
    if !out.success() {
        bail!("{}", err_line(&out.stderr, &out.stdout));
    }
    let psk = out.stdout.trim();
    if psk.is_empty() {
        bail!("No saved password stored for {name}");
    }
    Ok(psk.to_string())
}

pub fn forget_saved_wifi(name: &str) -> Result<String> {
    let out = run_capture("nmcli", &["connection", "delete", name])?;
    if !out.success() {
        bail!("{}", err_line(&out.stderr, &out.stdout));
    }
    Ok(format!("Forgot saved network {name}"))
}

// ---------- System Time, Timezone, NTP, Keyboard & Hostname ----------

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SystemControlSnapshot {
    pub local_time: String,
    pub timezone: String,
    pub ntp_active: bool,
    pub clock_synced: bool,
    pub hostname: String,
    pub keyboard_layouts: String,
    pub active_keymap: String,
    pub hyprland_keyboard_control: bool,
    pub system_locale: String,
}

pub fn load_system_control_snapshot() -> SystemControlSnapshot {
    let mut snap = SystemControlSnapshot::default();

    if let Ok(out) = run_capture("timedatectl", &["status"])
        && out.success()
    {
        parse_timedatectl_status(&out.stdout, &mut snap);
    }

    snap.hostname = std::fs::read_to_string("/proc/sys/kernel/hostname")
        .map(|s| s.trim().to_string())
        .unwrap_or_else(|_| "linux".into());

    if let Ok(out) = run_capture("localectl", &["status"])
        && out.success()
    {
        for line in out.stdout.lines() {
            let trimmed = line.trim();
            if let Some(rest) = trimmed.strip_prefix("System Locale:") {
                snap.system_locale = rest.trim().replace("LANG=", "");
            } else if let Some(rest) = trimmed.strip_prefix("X11 Layout:")
                && snap.keyboard_layouts.is_empty()
            {
                snap.keyboard_layouts = rest.trim().to_string();
            }
        }
    }

    if veyra_core::distro::hyprland_session()
        && let Ok(kb) = hypr_keyboard()
    {
        snap.keyboard_layouts = kb.layout.clone();
        snap.hyprland_keyboard_control = kb.can_switch();
        snap.active_keymap = kb.active_keymap;
    }

    if snap.active_keymap.is_empty() && !snap.keyboard_layouts.is_empty() {
        snap.active_keymap = snap.keyboard_layouts.clone();
    }
    snap
}

pub fn parse_timedatectl_status(stdout: &str, snap: &mut SystemControlSnapshot) {
    for line in stdout.lines() {
        let Some((k, v)) = line.split_once(':') else {
            continue;
        };
        let key = k.trim();
        let val = v.trim();
        match key {
            "Local time" => snap.local_time = val.to_string(),
            "Time zone" => {
                snap.timezone = val.split_whitespace().next().unwrap_or(val).to_string();
            }
            "System clock synchronized" => snap.clock_synced = val.eq_ignore_ascii_case("yes"),
            "NTP service" => snap.ntp_active = val.eq_ignore_ascii_case("active"),
            _ => {}
        }
    }
}

pub fn set_ntp_enabled(enable: bool) -> Result<String> {
    let val = if enable { "true" } else { "false" };
    let out = run_capture("pkexec", &["timedatectl", "set-ntp", val])
        .context("toggling NTP time sync")?;
    if !out.success() {
        bail!("{}", err_line(&out.stderr, &out.stdout));
    }
    Ok(format!(
        "Automatic network time {}",
        if enable { "enabled" } else { "disabled" }
    ))
}

pub fn set_system_timezone(tz: &str) -> Result<String> {
    let out = run_capture("pkexec", &["timedatectl", "set-timezone", tz])?;
    if !out.success() {
        bail!("{}", err_line(&out.stderr, &out.stdout));
    }
    Ok(format!("Timezone changed to {tz}"))
}

pub fn set_system_hostname(name: &str) -> Result<String> {
    let clean = name.trim();
    if clean.is_empty()
        || !clean
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-')
    {
        bail!("Hostname must contain only letters, numbers, and hyphens");
    }
    let out = run_capture("pkexec", &["hostnamectl", "set-hostname", clean])?;
    if !out.success() {
        bail!("{}", err_line(&out.stderr, &out.stdout));
    }
    Ok(format!("Hostname updated to {clean}"))
}

#[derive(Deserialize)]
struct Keyboard {
    name: String,
    #[serde(default)]
    main: bool,
    #[serde(default)]
    layout: String,
    #[serde(default)]
    active_keymap: String,
    active_layout_index: Option<usize>,
}

impl Keyboard {
    fn can_switch(&self) -> bool {
        !self.name.is_empty()
            && !self.name.starts_with('-')
            && self
                .layout
                .split(',')
                .filter(|s| !s.trim().is_empty())
                .count()
                > 1
    }
}

fn parse_keyboard(data: &str) -> Result<Keyboard> {
    #[derive(Deserialize)]
    struct Devices {
        keyboards: Vec<Keyboard>,
    }
    // An uninitialized virtual keyboard can produce a bare "none" in 0.57.
    let normalized = data.replace(
        "\"active_layout_index\": none",
        "\"active_layout_index\": null",
    );
    let mut devices = serde_json::from_str::<Devices>(&normalized)?.keyboards;
    devices.retain(|kb| !matches!(kb.active_keymap.as_str(), "none" | "error"));
    let index = devices
        .iter()
        .position(|kb| kb.main)
        .or_else(|| devices.iter().position(|kb| !kb.layout.is_empty()))
        .context("Hyprland reported no active keyboard")?;
    Ok(devices.swap_remove(index))
}

fn hypr_keyboard() -> Result<Keyboard> {
    parse_keyboard(&crate::probe::probe("hyprctl", &["-j", "devices"], "3")?)
}

pub fn switch_next_keyboard_layout() -> Result<String> {
    if !veyra_core::distro::hyprland_session() {
        bail!("Switching keyboard layouts requires an active Hyprland session");
    }
    let kb = hypr_keyboard()?;
    if !kb.can_switch() {
        bail!("The current keyboard needs at least two configured layouts");
    }
    let response = crate::probe::probe("hyprctl", &["switchxkblayout", &kb.name, "next"], "3")?;
    if response.trim() != "ok" {
        bail!("Hyprland: {}", response.trim());
    }
    let after = hypr_keyboard()?;
    if after.name != kb.name
        || (after.active_layout_index == kb.active_layout_index
            && after.active_keymap == kb.active_keymap)
    {
        bail!("Could not confirm the new keyboard layout. Refresh and check the active keyboard.");
    }
    Ok(format!(
        "Keyboard layout switched to {}",
        after.active_keymap
    ))
}

fn err_line(stderr: &str, stdout: &str) -> String {
    stderr
        .lines()
        .chain(stdout.lines())
        .map(str::trim)
        .find(|l| !l.is_empty())
        .unwrap_or("Operation failed")
        .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_saved_wifi_profiles_and_handles_colons() {
        let sample = "\
Irancell TF-i60 E1-2.4G:802-11-wireless:yes:yes
docker0:bridge:yes:yes
My:Home:WiFi:802-11-wireless:no:no
";
        let list = parse_saved_wifi_nmcli(sample);
        assert_eq!(list.len(), 2);
        assert_eq!(list[0].name, "Irancell TF-i60 E1-2.4G");
        assert!(list[0].active);
        assert!(list[0].autoconnect);
        assert_eq!(list[1].name, "My:Home:WiFi");
        assert!(!list[1].autoconnect);
    }

    #[test]
    fn hyprland_targets_the_main_keyboard_and_skips_single_layout_switches() {
        let data = r#"{"keyboards":[{"name":"video-bus","layout":"us"},{"name":"main-kb","layout":"us,ir","active_layout_index":1,"active_keymap":"Persian","main":true}]}"#;
        let kb = parse_keyboard(data).unwrap();
        assert_eq!(kb.name, "main-kb");
        assert_eq!(kb.active_keymap, "Persian");
        assert!(kb.can_switch());
        assert!(
            !parse_keyboard(&data.replace("us,ir", "us"))
                .unwrap()
                .can_switch()
        );
        assert!(parse_keyboard(r#"{"keyboards":[]}"#).is_err());
        let virtual_first = r#"{"keyboards":[{"name":"hl-virtual-keyboard","active_keymap":"none","active_layout_index": none,"main":true},{"name":"usb","layout":"us,ir","active_keymap":"English (US)"}]}"#;
        assert_eq!(parse_keyboard(virtual_first).unwrap().name, "usb");
    }

    #[test]
    fn parses_timedatectl_status_fields() {
        let sample = "\
               Local time: Sat 2026-12-26 12:08:00 +0330
                Time zone: Asia/Tehran (+0330, +0330)
System clock synchronized: yes
              NTP service: active
";
        let mut snap = SystemControlSnapshot::default();
        parse_timedatectl_status(sample, &mut snap);
        assert_eq!(snap.timezone, "Asia/Tehran");
        assert!(snap.clock_synced);
        assert!(snap.ntp_active);
    }
}
