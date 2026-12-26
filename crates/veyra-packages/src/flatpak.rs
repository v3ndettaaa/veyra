use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};
use veyra_core::run_capture;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum FlatpakPermGroup {
    SystemHardware,
    Filesystem,
}

impl FlatpakPermGroup {
    pub fn label(self) -> &'static str {
        match self {
            Self::SystemHardware => "System & hardware",
            Self::Filesystem => "Filesystem access",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum FlatpakPermKey {
    Network,
    Wayland,
    X11,
    Audio,
    GpuDri,
    AllDevices,
    Bluetooth,
    HomeDir,
    HostFiles,
    Downloads,
    Documents,
    Pictures,
}

impl FlatpakPermKey {
    pub const ALL: [Self; 12] = [
        Self::Network,
        Self::Wayland,
        Self::X11,
        Self::Audio,
        Self::GpuDri,
        Self::AllDevices,
        Self::Bluetooth,
        Self::HomeDir,
        Self::HostFiles,
        Self::Downloads,
        Self::Documents,
        Self::Pictures,
    ];

    pub fn group(self) -> FlatpakPermGroup {
        match self {
            Self::Network
            | Self::Wayland
            | Self::X11
            | Self::Audio
            | Self::GpuDri
            | Self::AllDevices
            | Self::Bluetooth => FlatpakPermGroup::SystemHardware,
            Self::HomeDir
            | Self::HostFiles
            | Self::Downloads
            | Self::Documents
            | Self::Pictures => FlatpakPermGroup::Filesystem,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Network => "Network access",
            Self::Wayland => "Wayland display",
            Self::X11 => "X11 windowing",
            Self::Audio => "Audio (PipeWire / PulseAudio)",
            Self::GpuDri => "GPU acceleration",
            Self::AllDevices => "All devices (webcam, USB, controllers)",
            Self::Bluetooth => "Bluetooth",
            Self::HomeDir => "Home folder",
            Self::HostFiles => "All host system files",
            Self::Downloads => "Downloads folder",
            Self::Documents => "Documents folder",
            Self::Pictures => "Pictures folder",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            Self::Network => "Allow outbound and inbound internet connections",
            Self::Wayland => "Native Wayland compositor rendering",
            Self::X11 => "Legacy X11 / XWayland window fallback",
            Self::Audio => "Play and record audio via desktop sound server",
            Self::GpuDri => "OpenGL / Vulkan hardware graphics acceleration",
            Self::AllDevices => "Direct access to cameras, gamepads, and raw USB",
            Self::Bluetooth => "Communicate with Bluetooth adapters and devices",
            Self::HomeDir => "Read and write files inside your home directory",
            Self::HostFiles => "Full access to host filesystem (excluding /usr)",
            Self::Downloads => "Access ~/Downloads directory",
            Self::Documents => "Access ~/Documents directory",
            Self::Pictures => "Access ~/Pictures directory",
        }
    }

    pub fn context_field(self) -> &'static str {
        match self {
            Self::Network => "shared",
            Self::Wayland | Self::X11 | Self::Audio => "sockets",
            Self::GpuDri | Self::AllDevices => "devices",
            Self::Bluetooth => "features",
            Self::HomeDir
            | Self::HostFiles
            | Self::Downloads
            | Self::Documents
            | Self::Pictures => "filesystems",
        }
    }

    pub fn token_aliases(self) -> &'static [&'static str] {
        match self {
            Self::Network => &["network"],
            Self::Wayland => &["wayland"],
            Self::X11 => &["x11", "fallback-x11"],
            Self::Audio => &["pulseaudio"],
            Self::GpuDri => &["dri"],
            Self::AllDevices => &["all"],
            Self::Bluetooth => &["bluetooth"],
            Self::HomeDir => &["home"],
            Self::HostFiles => &["host"],
            Self::Downloads => &["xdg-download"],
            Self::Documents => &["xdg-documents"],
            Self::Pictures => &["xdg-pictures"],
        }
    }

    pub fn override_flags(self, enable: bool) -> Vec<&'static str> {
        match (self, enable) {
            (Self::Network, true) => vec!["--share=network"],
            (Self::Network, false) => vec!["--unshare=network"],
            (Self::Wayland, true) => vec!["--socket=wayland"],
            (Self::Wayland, false) => vec!["--nosocket=wayland"],
            (Self::X11, true) => vec!["--socket=fallback-x11"],
            (Self::X11, false) => vec!["--nosocket=x11", "--nosocket=fallback-x11"],
            (Self::Audio, true) => vec!["--socket=pulseaudio"],
            (Self::Audio, false) => vec!["--nosocket=pulseaudio"],
            (Self::GpuDri, true) => vec!["--device=dri"],
            (Self::GpuDri, false) => vec!["--nodevice=dri"],
            (Self::AllDevices, true) => vec!["--device=all"],
            (Self::AllDevices, false) => vec!["--nodevice=all"],
            (Self::Bluetooth, true) => vec!["--allow=bluetooth"],
            (Self::Bluetooth, false) => vec!["--disallow=bluetooth"],
            (Self::HomeDir, true) => vec!["--filesystem=home"],
            (Self::HomeDir, false) => vec!["--nofilesystem=home"],
            (Self::HostFiles, true) => vec!["--filesystem=host"],
            (Self::HostFiles, false) => vec!["--nofilesystem=host"],
            (Self::Downloads, true) => vec!["--filesystem=xdg-download"],
            (Self::Downloads, false) => vec!["--nofilesystem=xdg-download"],
            (Self::Documents, true) => vec!["--filesystem=xdg-documents"],
            (Self::Documents, false) => vec!["--nofilesystem=xdg-documents"],
            (Self::Pictures, true) => vec!["--filesystem=xdg-pictures"],
            (Self::Pictures, false) => vec!["--nofilesystem=xdg-pictures"],
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FlatpakPermState {
    pub key: FlatpakPermKey,
    pub enabled: bool,
    pub read_only: bool,
    pub overridden: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct FlatpakPermissionsReport {
    pub app_id: String,
    pub items: Vec<FlatpakPermState>,
    pub custom_paths: Vec<String>,
    pub modified_count: usize,
    pub has_any_user_overrides: bool,
}

pub fn load_flatpak_permissions(app_id: &str) -> FlatpakPermissionsReport {
    let base_ini = run_capture("flatpak", &["info", "--show-permissions", app_id])
        .ok()
        .filter(|o| o.success())
        .map(|o| o.stdout)
        .unwrap_or_default();

    let override_ini = run_capture("flatpak", &["override", "--user", "--show", app_id])
        .ok()
        .filter(|o| o.success())
        .map(|o| o.stdout)
        .unwrap_or_default();

    parse_flatpak_permissions(app_id, &base_ini, &override_ini)
}

pub fn parse_flatpak_permissions(
    app_id: &str,
    base_ini: &str,
    override_ini: &str,
) -> FlatpakPermissionsReport {
    let base_ctx = parse_context_section(base_ini);
    let over_ctx = parse_context_section(override_ini);

    let has_any_user_overrides = override_ini
        .lines()
        .map(str::trim)
        .any(|l| !l.is_empty() && !l.starts_with('#') && !l.starts_with('['));

    let mut items = Vec::with_capacity(FlatpakPermKey::ALL.len());
    let mut modified_count = 0usize;

    for key in FlatpakPermKey::ALL {
        let field = key.context_field();
        let aliases = key.token_aliases();

        let base_val = resolve_token_state(base_ctx.get(field), aliases);
        let over_val = resolve_token_state(over_ctx.get(field), aliases);

        // `devices=all` implies GPU DRI unless explicitly negated
        let (mut enabled, read_only) = match (base_val, over_val) {
            (_, Some((en, ro))) => (en, ro),
            (Some((en, ro)), None) => (en, ro),
            (None, None) => (false, false),
        };
        if key == FlatpakPermKey::GpuDri && !enabled && over_val.is_none() {
            let all_dev = resolve_token_state(over_ctx.get("devices"), &["all"])
                .or_else(|| resolve_token_state(base_ctx.get("devices"), &["all"]));
            if all_dev.is_some_and(|(en, _)| en) {
                enabled = true;
            }
        }

        let overridden = over_val.is_some();
        if overridden {
            modified_count += 1;
        }

        items.push(FlatpakPermState {
            key,
            enabled,
            read_only,
            overridden,
        });
    }

    // Collect non-standard custom filesystem paths (e.g. ~/.config/Vencord/dist, xdg-videos:ro)
    let known_fs: HashSet<&str> = [
        "home",
        "host",
        "xdg-download",
        "xdg-documents",
        "xdg-pictures",
    ]
    .into_iter()
    .collect();
    let mut custom_paths = Vec::new();
    let mut seen_custom = HashSet::new();
    for tokens in [base_ctx.get("filesystems"), over_ctx.get("filesystems")]
        .into_iter()
        .flatten()
    {
        for raw in tokens {
            let clean = raw.trim_start_matches('!');
            let path_part = strip_fs_mode(clean).0;
            if !path_part.is_empty()
                && !known_fs.contains(path_part)
                && seen_custom.insert(raw.clone())
            {
                custom_paths.push(raw.clone());
            }
        }
    }

    FlatpakPermissionsReport {
        app_id: app_id.to_string(),
        items,
        custom_paths,
        modified_count,
        has_any_user_overrides,
    }
}

pub fn set_flatpak_permission(
    app_id: &str,
    key: FlatpakPermKey,
    enable: bool,
) -> Result<String> {
    let mut args: Vec<&str> = vec!["override", "--user"];
    args.extend(key.override_flags(enable));
    args.push(app_id);

    let out = run_capture("flatpak", &args)
        .with_context(|| format!("updating Flatpak override for {app_id}"))?;
    if !out.success() {
        let msg = out
            .stderr
            .lines()
            .chain(out.stdout.lines())
            .map(str::trim)
            .find(|l| !l.is_empty())
            .unwrap_or("flatpak override failed");
        bail!("{msg}");
    }
    Ok(format!(
        "{} {} for {}",
        if enable { "Allowed" } else { "Revoked" },
        key.label().to_lowercase(),
        app_id
    ))
}

pub fn reset_flatpak_overrides(app_id: &str) -> Result<String> {
    let out = run_capture("flatpak", &["override", "--user", "--reset", app_id])
        .with_context(|| format!("resetting Flatpak overrides for {app_id}"))?;
    if !out.success() {
        let msg = out
            .stderr
            .lines()
            .chain(out.stdout.lines())
            .map(str::trim)
            .find(|l| !l.is_empty())
            .unwrap_or("flatpak override --reset failed");
        bail!("{msg}");
    }
    Ok(format!("Reset permissions for {app_id} to defaults"))
}

fn parse_context_section(ini: &str) -> BTreeMap<String, Vec<String>> {
    let mut map: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut in_context = false;

    for raw in ini.lines() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if line.starts_with('[') && line.ends_with(']') {
            in_context = line == "[Context]";
            continue;
        }
        if !in_context {
            continue;
        }
        if let Some((k, v)) = line.split_once('=') {
            let tokens: Vec<String> = v
                .split(';')
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(String::from)
                .collect();
            map.entry(k.trim().to_string()).or_default().extend(tokens);
        }
    }

    map
}

fn strip_fs_mode(token: &str) -> (&str, bool) {
    if let Some(base) = token.strip_suffix(":ro") {
        (base, true)
    } else if let Some(base) = token.strip_suffix(":rw") {
        (base, false)
    } else if let Some(base) = token.strip_suffix(":create") {
        (base, false)
    } else {
        (token, false)
    }
}

fn resolve_token_state(tokens: Option<&Vec<String>>, aliases: &[&str]) -> Option<(bool, bool)> {
    let tokens = tokens?;
    let mut state: Option<(bool, bool)> = None;
    for raw in tokens {
        let negated = raw.starts_with('!');
        let clean = raw.trim_start_matches('!');
        let (base, ro) = strip_fs_mode(clean);
        if aliases.iter().any(|a| a.eq_ignore_ascii_case(base)) {
            state = Some((!negated, !negated && ro));
        }
    }
    state
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_discord_permissions_and_applies_user_overrides() {
        let base = r#"[Context]
shared=ipc;network;
sockets=pcsc;pulseaudio;wayland;x11;
devices=all;
filesystems=xdg-download;xdg-pictures:ro;xdg-videos:ro;/home/v3/.config/Vencord/dist;
"#;
        let overrides = r#"[Context]
shared=!network;
filesystems=home;
"#;

        let report = parse_flatpak_permissions("com.discordapp.Discord", base, overrides);
        let find = |k: FlatpakPermKey| report.items.iter().find(|i| i.key == k).unwrap();

        assert!(!find(FlatpakPermKey::Network).enabled);
        assert!(find(FlatpakPermKey::Network).overridden);
        assert!(find(FlatpakPermKey::Wayland).enabled);
        assert!(!find(FlatpakPermKey::Wayland).overridden);
        assert!(find(FlatpakPermKey::GpuDri).enabled); // implied by devices=all
        assert!(find(FlatpakPermKey::HomeDir).enabled);
        assert!(find(FlatpakPermKey::HomeDir).overridden);
        assert!(find(FlatpakPermKey::Pictures).enabled);
        assert!(find(FlatpakPermKey::Pictures).read_only);
        assert_eq!(report.modified_count, 2);
        assert!(report.has_any_user_overrides);
        assert!(report
            .custom_paths
            .iter()
            .any(|p| p.contains("Vencord")));
    }

    #[test]
    fn builds_exact_flatpak_override_args() {
        assert_eq!(
            FlatpakPermKey::Network.override_flags(false),
            vec!["--unshare=network"]
        );
        assert_eq!(
            FlatpakPermKey::X11.override_flags(false),
            vec!["--nosocket=x11", "--nosocket=fallback-x11"]
        );
        assert_eq!(
            FlatpakPermKey::HomeDir.override_flags(true),
            vec!["--filesystem=home"]
        );
    }
}
