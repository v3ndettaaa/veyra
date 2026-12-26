use crate::model::{
    InstalledPackage, PackageInventory, PackageSource, PendingUpdate, UpgradeAction,
};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use veyra_core::{IconResolver, SystemCapabilities, run_capture};

/// Collects installed apps and packages across all detected package managers on the host.
pub fn load_package_inventory(caps: &SystemCapabilities) -> PackageInventory {
    let mut all = Vec::new();
    let gui_desktop_map = scan_system_gui_desktop_names();
    let icons = IconResolver::build();

    if caps.pacman {
        all.extend(load_pacman_packages(&gui_desktop_map, &icons));
    } else if caps.dpkg {
        all.extend(load_dpkg_packages(&gui_desktop_map, &icons));
    } else if caps.rpm {
        let source = if caps.zypper {
            PackageSource::Zypper
        } else {
            PackageSource::Dnf
        };
        all.extend(load_rpm_packages(source, &gui_desktop_map, &icons));
    }

    if caps.flatpak {
        all.extend(load_flatpak_packages(&icons));
    }

    if caps.snap {
        all.extend(load_snap_packages(&icons));
    }

    PackageInventory::from_packages(all)
}

/// Checks for available updates across all active package managers without requiring root.
pub fn check_all_updates(caps: &SystemCapabilities) -> Vec<PendingUpdate> {
    let mut updates = Vec::new();

    if caps.pacman {
        if caps.checkupdates
            && let Ok(out) = run_capture("checkupdates", &[])
            && (out.success() || !out.stdout.trim().is_empty())
        {
            updates.extend(parse_pacman_update_lines(
                &out.stdout,
                PackageSource::PacmanOfficial,
                "Official",
            ));
        }
        if let Some(helper) = caps.aur_helper()
            && let Ok(out) = run_capture(helper, &["-Qua"])
            && !out.stdout.trim().is_empty()
        {
            updates.extend(parse_pacman_update_lines(
                &out.stdout,
                PackageSource::ArchAur,
                "AUR",
            ));
        }
    } else if caps.apt {
        if let Ok(out) = run_capture("apt", &["list", "--upgradable"]) {
            updates.extend(parse_apt_upgradable(&out.stdout));
        }
    } else if caps.dnf {
        if let Ok(out) = run_capture("dnf", &["check-update", "-q"]) {
            updates.extend(parse_dnf_updates(&out.stdout));
        }
    } else if caps.zypper
        && let Ok(out) = run_capture("zypper", &["--non-interactive", "list-updates"])
    {
        updates.extend(parse_zypper_updates(&out.stdout));
    }

    if caps.flatpak
        && let Ok(out) = run_capture(
            "flatpak",
            &[
                "remote-ls",
                "--updates",
                "--columns=application,version,origin",
            ],
        )
        && out.success()
    {
        updates.extend(parse_flatpak_updates(&out.stdout));
    }

    if caps.snap
        && let Ok(out) = run_capture("snap", &["refresh", "--list"])
        && out.success()
    {
        updates.extend(parse_snap_updates(&out.stdout));
    }

    updates
}

pub fn list_arch_orphans(caps: &SystemCapabilities) -> Vec<String> {
    if !caps.pacman {
        return Vec::new();
    }
    match run_capture("pacman", &["-Qdtq"]) {
        Ok(out) if !out.stdout.trim().is_empty() => out
            .stdout
            .lines()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(String::from)
            .collect(),
        _ => Vec::new(),
    }
}

pub fn inspect_flatpak_permissions(app_id: &str) -> Vec<String> {
    let Ok(out) = run_capture("flatpak", &["info", "--show-permissions", app_id]) else {
        return Vec::new();
    };
    if !out.success() {
        return Vec::new();
    }
    out.stdout
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .map(String::from)
        .collect()
}

pub fn build_upgrade_action(source: PackageSource, caps: &SystemCapabilities) -> Option<UpgradeAction> {
    match source {
        PackageSource::PacmanOfficial => Some(UpgradeAction {
            title: "Upgrade Arch Official Packages".to_string(),
            program: "pacman".to_string(),
            args: vec!["-Syu".into(), "--noconfirm".into()],
            privileged: true,
        }),
        PackageSource::ArchAur => caps.aur_helper().map(|helper| {
            let mut args = vec!["-Sua".into(), "--noconfirm".into()];
            if helper == "paru" {
                args.push("--skipreview".into());
            } else {
                args.extend([
                    "--answerdiff".into(),
                    "None".into(),
                    "--answerclean".into(),
                    "None".into(),
                    "--answeredit".into(),
                    "None".into(),
                ]);
            }
            if caps.pkexec {
                args.extend([
                    "--nosudoloop".into(),
                    "--sudo".into(),
                    "pkexec".into(),
                    "--sudoflags".into(),
                    String::new(),
                ]);
            }
            UpgradeAction {
                title: format!("Upgrade AUR Packages ({helper})"),
                program: helper.to_string(),
                args,
                privileged: false,
            }
        }),
        PackageSource::Flatpak => Some(UpgradeAction {
            title: "Upgrade Flatpak Apps & Runtimes".to_string(),
            program: "flatpak".to_string(),
            args: vec!["update".into(), "-y".into()],
            privileged: false,
        }),
        PackageSource::Snap => Some(UpgradeAction {
            title: "Refresh Snap Packages".to_string(),
            program: "snap".to_string(),
            args: vec!["refresh".into()],
            privileged: true,
        }),
        PackageSource::Apt => Some(UpgradeAction {
            title: "Upgrade APT Packages".to_string(),
            program: "apt-get".to_string(),
            args: vec!["upgrade".into(), "-y".into()],
            privileged: true,
        }),
        PackageSource::Dnf => Some(UpgradeAction {
            title: "Upgrade DNF Packages".to_string(),
            program: "dnf".to_string(),
            args: vec!["upgrade".into(), "-y".into()],
            privileged: true,
        }),
        PackageSource::Zypper => Some(UpgradeAction {
            title: "Upgrade Zypper Packages".to_string(),
            program: "zypper".to_string(),
            args: vec!["--non-interactive".into(), "update".into()],
            privileged: true,
        }),
        PackageSource::LocalDesktop => None,
    }
}

pub fn build_remove_action(pkg: &InstalledPackage) -> Option<UpgradeAction> {
    match pkg.source {
        PackageSource::PacmanOfficial | PackageSource::ArchAur => Some(UpgradeAction {
            title: format!("Remove {}", pkg.name),
            program: "pacman".to_string(),
            args: vec!["-Rns".into(), "--noconfirm".into(), pkg.name.clone()],
            privileged: true,
        }),
        PackageSource::Flatpak => Some(UpgradeAction {
            title: format!("Uninstall Flatpak {}", pkg.display_name),
            program: "flatpak".to_string(),
            args: vec!["uninstall".into(), "-y".into(), pkg.name.clone()],
            privileged: false,
        }),
        PackageSource::Snap => Some(UpgradeAction {
            title: format!("Remove Snap {}", pkg.name),
            program: "snap".to_string(),
            args: vec!["remove".into(), pkg.name.clone()],
            privileged: true,
        }),
        PackageSource::Apt => Some(UpgradeAction {
            title: format!("Remove {}", pkg.name),
            program: "apt-get".to_string(),
            args: vec!["remove".into(), "-y".into(), pkg.name.clone()],
            privileged: true,
        }),
        PackageSource::Dnf => Some(UpgradeAction {
            title: format!("Remove {}", pkg.name),
            program: "dnf".to_string(),
            args: vec!["remove".into(), "-y".into(), pkg.name.clone()],
            privileged: true,
        }),
        PackageSource::Zypper => Some(UpgradeAction {
            title: format!("Remove {}", pkg.name),
            program: "zypper".to_string(),
            args: vec!["--non-interactive".into(), "remove".into(), pkg.name.clone()],
            privileged: true,
        }),
        PackageSource::LocalDesktop => None,
    }
}

pub struct DesktopHint {
    pub display_name: String,
    pub exec: String,
    pub icon: Option<String>,
}

fn scan_system_gui_desktop_names() -> HashMap<String, DesktopHint> {
    let mut map = HashMap::new();
    let mut dirs_to_scan = vec![
        std::path::PathBuf::from("/usr/share/applications"),
        std::path::PathBuf::from("/usr/local/share/applications"),
    ];
    if let Some(data) = dirs::data_local_dir() {
        dirs_to_scan.push(data.join("applications"));
    }

    for dir in dirs_to_scan {
        let Ok(entries) = fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().and_then(|e| e.to_str()) != Some("desktop") {
                continue;
            }
            if let Some((keys, hint)) = parse_light_desktop(&path) {
                for key in keys {
                    map.entry(key).or_insert_with(|| DesktopHint {
                        display_name: hint.display_name.clone(),
                        exec: hint.exec.clone(),
                        icon: hint.icon.clone(),
                    });
                }
            }
        }
    }
    map
}

fn parse_light_desktop(path: &Path) -> Option<(Vec<String>, DesktopHint)> {
    let text = fs::read_to_string(path).ok()?;
    let mut in_main = false;
    let mut name = String::new();
    let mut exec = String::new();
    let mut icon = None;
    let mut no_display = false;

    for raw in text.lines() {
        let line = raw.trim();
        if line.starts_with('[') && line.ends_with(']') {
            in_main = line == "[Desktop Entry]";
            continue;
        }
        if !in_main {
            continue;
        }
        if let Some((k, v)) = line.split_once('=') {
            match k.trim() {
                "Name" if name.is_empty() => name = v.trim().to_string(),
                "Exec" if exec.is_empty() => exec = v.trim().to_string(),
                "Icon" if icon.is_none() => {
                    let val = v.trim();
                    if !val.is_empty() {
                        icon = Some(val.to_string());
                    }
                }
                "NoDisplay" if v.trim().eq_ignore_ascii_case("true") => no_display = true,
                _ => {}
            }
        }
    }

    if no_display || name.is_empty() || exec.is_empty() {
        return None;
    }

    let mut keys = Vec::new();
    if let Some(stem) = path.file_stem().and_then(|s| s.to_str()) {
        keys.push(stem.to_lowercase());
    }
    // Extract first executable basename from Exec=
    if let Some(first_tok) = exec.split_whitespace().next() {
        let cleaned = first_tok.trim_matches('"').trim_matches('\'');
        if let Some(base) = Path::new(cleaned).file_name().and_then(|n| n.to_str()) {
            keys.push(base.to_lowercase());
        }
    }
    keys.push(name.to_lowercase());

    Some((keys, DesktopHint { display_name: name, exec, icon }))
}

fn load_pacman_packages(
    gui_map: &HashMap<String, DesktopHint>,
    icons: &IconResolver,
) -> Vec<InstalledPackage> {
    let foreign: HashSet<String> = run_capture("pacman", &["-Qmq"])
        .ok()
        .map(|o| {
            o.stdout
                .lines()
                .map(|l| l.trim().to_string())
                .filter(|s| !s.is_empty())
                .collect()
        })
        .unwrap_or_default();

    let Ok(out) = run_capture("pacman", &["-Qi"]) else {
        return Vec::new();
    };
    if !out.success() {
        return Vec::new();
    }

    let mut pkgs = parse_pacman_qi(&out.stdout, &foreign, gui_map);
    for pkg in &mut pkgs {
        let key_lower = pkg.name.to_lowercase();
        let base_key = key_lower
            .trim_end_matches("-bin")
            .trim_end_matches("-git");
        let hint_icon = gui_map
            .get(&key_lower)
            .or_else(|| gui_map.get(base_key))
            .and_then(|h| h.icon.as_deref());
        pkg.icon_path = hint_icon
            .and_then(|spec| icons.resolve(spec))
            .or_else(|| {
                if pkg.is_gui_app {
                    icons.resolve(base_key)
                } else {
                    None
                }
            });
    }
    pkgs
}

pub fn parse_pacman_qi(
    stdout: &str,
    foreign: &HashSet<String>,
    gui_map: &HashMap<String, DesktopHint>,
) -> Vec<InstalledPackage> {
    let mut pkgs = Vec::new();

    for block in stdout.split("\n\n") {
        let mut name = String::new();
        let mut version = String::new();
        let mut description = String::new();
        let mut url = None;
        let mut size_bytes = 0u64;
        let mut install_date = None;
        let mut explicit = false;

        for line in block.lines() {
            let Some((k, v)) = line.split_once(':') else {
                continue;
            };
            let key = k.trim();
            let val = v.trim();
            match key {
                "Name" => name = val.to_string(),
                "Version" => version = val.to_string(),
                "Description" => description = val.to_string(),
                "URL" if val != "None" => url = Some(val.to_string()),
                "Installed Size" => size_bytes = parse_human_size(val),
                "Install Date" => install_date = Some(val.to_string()),
                "Install Reason" => explicit = val.to_lowercase().contains("explicitly"),
                _ => {}
            }
        }

        if name.is_empty() {
            continue;
        }

        let is_aur = foreign.contains(&name);
        let source = if is_aur {
            PackageSource::ArchAur
        } else {
            PackageSource::PacmanOfficial
        };
        let repo_detail = if is_aur {
            "AUR".to_string()
        } else {
            "Official".to_string()
        };

        let key_lower = name.to_lowercase();
        let base_key = key_lower
            .trim_end_matches("-bin")
            .trim_end_matches("-git");
        let hint = gui_map.get(&key_lower).or_else(|| gui_map.get(base_key));

        pkgs.push(InstalledPackage {
            id: format!("pacman:{name}"),
            display_name: hint
                .map(|h| h.display_name.clone())
                .unwrap_or_else(|| name.clone()),
            name,
            version,
            source,
            repo_detail,
            size_bytes,
            description,
            explicit,
            is_gui_app: hint.is_some(),
            install_date,
            homepage: url,
            exec_cmd: hint.map(|h| h.exec.clone()),
            icon_path: None,
        });
    }

    pkgs
}

fn load_flatpak_packages(icons: &IconResolver) -> Vec<InstalledPackage> {
    let Ok(out) = run_capture(
        "flatpak",
        &[
            "list",
            "--app",
            "--columns=application,name,version,origin,size,description",
        ],
    ) else {
        return Vec::new();
    };
    if !out.success() {
        return Vec::new();
    }
    let mut pkgs = parse_flatpak_list(&out.stdout);
    for pkg in &mut pkgs {
        pkg.icon_path = icons
            .resolve(&pkg.name)
            .or_else(|| icons.resolve(&pkg.display_name));
    }
    pkgs
}

pub fn parse_flatpak_list(stdout: &str) -> Vec<InstalledPackage> {
    let mut pkgs = Vec::new();
    for line in stdout.lines() {
        if line.trim().is_empty() {
            continue;
        }
        let cols: Vec<&str> = line.split('\t').collect();
        if cols.len() < 4 {
            continue;
        }
        let app_id = cols[0].trim().to_string();
        let display_name = cols[1].trim().to_string();
        let version = cols[2].trim().to_string();
        let origin = cols[3].trim().to_string();
        let size_bytes = cols.get(4).map(|s| parse_human_size(s)).unwrap_or(0);
        let description = cols
            .get(5)
            .map(|s| s.trim().to_string())
            .unwrap_or_default();

        pkgs.push(InstalledPackage {
            id: format!("flatpak:{app_id}"),
            display_name: if display_name.is_empty() {
                app_id.clone()
            } else {
                display_name
            },
            exec_cmd: Some(format!("flatpak run {app_id}")),
            name: app_id,
            version,
            source: PackageSource::Flatpak,
            repo_detail: if origin.is_empty() {
                "flathub".to_string()
            } else {
                origin
            },
            size_bytes,
            description,
            explicit: true,
            is_gui_app: true,
            install_date: None,
            homepage: None,
            icon_path: None,
        });
    }
    pkgs
}

fn load_snap_packages(icons: &IconResolver) -> Vec<InstalledPackage> {
    let Ok(out) = run_capture("snap", &["list"]) else {
        return Vec::new();
    };
    if !out.success() {
        return Vec::new();
    }
    let mut pkgs = Vec::new();
    for line in out.stdout.lines().skip(1) {
        let cols: Vec<&str> = line.split_whitespace().collect();
        if cols.len() < 4 {
            continue;
        }
        let name = cols[0].to_string();
        let version = cols[1].to_string();
        let tracking = cols[3].to_string();
        let is_base = matches!(
            name.as_str(),
            "bare" | "core" | "core18" | "core20" | "core22" | "core24" | "snapd"
        ) || name.starts_with("gnome-")
            || name.starts_with("gtk-common");

        let icon_path = if !is_base {
            resolve_snap_icon(&name).or_else(|| icons.resolve(&name))
        } else {
            None
        };

        pkgs.push(InstalledPackage {
            id: format!("snap:{name}"),
            display_name: name.clone(),
            exec_cmd: (!is_base).then(|| format!("snap run {name}")),
            name,
            version,
            source: PackageSource::Snap,
            repo_detail: tracking,
            size_bytes: 0,
            description: "Snap package".to_string(),
            explicit: !is_base,
            is_gui_app: !is_base,
            install_date: None,
            homepage: None,
            icon_path,
        });
    }
    pkgs
}

fn resolve_snap_icon(snap_name: &str) -> Option<PathBuf> {
    let gui_dir = PathBuf::from("/snap").join(snap_name).join("current/meta/gui");
    for ext in ["png", "svg"] {
        let p = gui_dir.join(format!("icon.{ext}"));
        if p.is_file() {
            return Some(p);
        }
    }
    None
}

fn load_dpkg_packages(
    gui_map: &HashMap<String, DesktopHint>,
    icons: &IconResolver,
) -> Vec<InstalledPackage> {
    let Ok(out) = run_capture(
        "dpkg-query",
        &[
            "-W",
            "-f=${Package}\t${Version}\t${Installed-Size}\t${binary:Summary}\n",
        ],
    ) else {
        return Vec::new();
    };
    if !out.success() {
        return Vec::new();
    }
    let mut pkgs = Vec::new();
    for line in out.stdout.lines() {
        let cols: Vec<&str> = line.split('\t').collect();
        if cols.len() < 4 {
            continue;
        }
        let name = cols[0].trim().to_string();
        let version = cols[1].trim().to_string();
        let size_bytes = cols[2].trim().parse::<u64>().unwrap_or(0) * 1024;
        let description = cols[3].trim().to_string();
        let hint = gui_map.get(&name.to_lowercase());
        let icon_path = hint
            .and_then(|h| h.icon.as_deref())
            .and_then(|spec| icons.resolve(spec));
        pkgs.push(InstalledPackage {
            id: format!("apt:{name}"),
            display_name: hint
                .map(|h| h.display_name.clone())
                .unwrap_or_else(|| name.clone()),
            name,
            version,
            source: PackageSource::Apt,
            repo_detail: "APT".to_string(),
            size_bytes,
            description,
            explicit: hint.is_some(),
            is_gui_app: hint.is_some(),
            install_date: None,
            homepage: None,
            exec_cmd: hint.map(|h| h.exec.clone()),
            icon_path,
        });
    }
    pkgs
}

fn load_rpm_packages(
    source: PackageSource,
    gui_map: &HashMap<String, DesktopHint>,
    icons: &IconResolver,
) -> Vec<InstalledPackage> {
    let Ok(out) = run_capture(
        "rpm",
        &[
            "-qa",
            "--qf",
            "%{NAME}\t%{VERSION}-%{RELEASE}\t%{SIZE}\t%{SUMMARY}\n",
        ],
    ) else {
        return Vec::new();
    };
    if !out.success() {
        return Vec::new();
    }
    let mut pkgs = Vec::new();
    for line in out.stdout.lines() {
        let cols: Vec<&str> = line.split('\t').collect();
        if cols.len() < 4 {
            continue;
        }
        let name = cols[0].trim().to_string();
        let version = cols[1].trim().to_string();
        let size_bytes = cols[2].trim().parse::<u64>().unwrap_or(0);
        let description = cols[3].trim().to_string();
        let hint = gui_map.get(&name.to_lowercase());
        let icon_path = hint
            .and_then(|h| h.icon.as_deref())
            .and_then(|spec| icons.resolve(spec));
        pkgs.push(InstalledPackage {
            id: format!("rpm:{name}"),
            display_name: hint
                .map(|h| h.display_name.clone())
                .unwrap_or_else(|| name.clone()),
            name,
            version,
            source,
            repo_detail: source.label().to_string(),
            size_bytes,
            description,
            explicit: hint.is_some(),
            is_gui_app: hint.is_some(),
            install_date: None,
            homepage: None,
            exec_cmd: hint.map(|h| h.exec.clone()),
            icon_path,
        });
    }
    pkgs
}

pub fn parse_pacman_update_lines(
    stdout: &str,
    source: PackageSource,
    repo_detail: &str,
) -> Vec<PendingUpdate> {
    let mut out = Vec::new();
    for line in stdout.lines() {
        // Format: `pkg-name 1.0-1 -> 1.1-1`
        let parts: Vec<&str> = line.split_whitespace().collect();
        if parts.len() >= 4 && parts[2] == "->" {
            out.push(PendingUpdate {
                name: parts[0].to_string(),
                source,
                current_version: parts[1].to_string(),
                new_version: parts[3].to_string(),
                repo_detail: repo_detail.to_string(),
            });
        }
    }
    out
}

fn parse_flatpak_updates(stdout: &str) -> Vec<PendingUpdate> {
    let mut out = Vec::new();
    for line in stdout.lines() {
        let cols: Vec<&str> = line.split('\t').collect();
        if cols.is_empty() || cols[0].trim().is_empty() {
            continue;
        }
        out.push(PendingUpdate {
            name: cols[0].trim().to_string(),
            source: PackageSource::Flatpak,
            current_version: "installed".to_string(),
            new_version: cols
                .get(1)
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| "latest".to_string()),
            repo_detail: cols
                .get(2)
                .map(|s| s.trim().to_string())
                .unwrap_or_else(|| "flathub".to_string()),
        });
    }
    out
}

fn parse_snap_updates(stdout: &str) -> Vec<PendingUpdate> {
    let mut out = Vec::new();
    for line in stdout.lines().skip(1) {
        let cols: Vec<&str> = line.split_whitespace().collect();
        if cols.len() >= 2 {
            out.push(PendingUpdate {
                name: cols[0].to_string(),
                source: PackageSource::Snap,
                current_version: "installed".to_string(),
                new_version: cols[1].to_string(),
                repo_detail: "Snapcraft".to_string(),
            });
        }
    }
    out
}

fn parse_apt_upgradable(stdout: &str) -> Vec<PendingUpdate> {
    let mut out = Vec::new();
    for line in stdout.lines() {
        if !line.contains('/') || line.starts_with("Listing") {
            continue;
        }
        let Some((name, rest)) = line.split_once('/') else {
            continue;
        };
        let toks: Vec<&str> = rest.split_whitespace().collect();
        let new_ver = toks.get(1).copied().unwrap_or("latest").to_string();
        let cur_ver = line
            .split("upgradable from: ")
            .nth(1)
            .map(|s| s.trim_end_matches(']').to_string())
            .unwrap_or_else(|| "installed".to_string());
        out.push(PendingUpdate {
            name: name.to_string(),
            source: PackageSource::Apt,
            current_version: cur_ver,
            new_version: new_ver,
            repo_detail: "APT".to_string(),
        });
    }
    out
}

fn parse_dnf_updates(stdout: &str) -> Vec<PendingUpdate> {
    let mut out = Vec::new();
    for line in stdout.lines() {
        let cols: Vec<&str> = line.split_whitespace().collect();
        if cols.len() >= 3 && cols[0].contains('.') {
            out.push(PendingUpdate {
                name: cols[0].split('.').next().unwrap_or(cols[0]).to_string(),
                source: PackageSource::Dnf,
                current_version: "installed".to_string(),
                new_version: cols[1].to_string(),
                repo_detail: cols[2].to_string(),
            });
        }
    }
    out
}

fn parse_zypper_updates(stdout: &str) -> Vec<PendingUpdate> {
    let mut out = Vec::new();
    for line in stdout.lines() {
        let cols: Vec<&str> = line.split('|').map(str::trim).collect();
        if cols.len() >= 5 && cols[0] == "v" {
            out.push(PendingUpdate {
                name: cols[2].to_string(),
                source: PackageSource::Zypper,
                current_version: cols[3].to_string(),
                new_version: cols[4].to_string(),
                repo_detail: cols[1].to_string(),
            });
        }
    }
    out
}

pub fn parse_human_size(text: &str) -> u64 {
    let clean = text.replace('\u{a0}', " ");
    let parts: Vec<&str> = clean.split_whitespace().collect();
    if parts.is_empty() {
        return 0;
    }
    let val: f64 = parts[0].replace(',', ".").parse().unwrap_or(0.0);
    let unit = parts.get(1).copied().unwrap_or("B").to_lowercase();
    let mult: f64 = match unit.as_str() {
        "kib" | "kb" | "k" => 1024.0,
        "mib" | "mb" | "m" => 1024.0 * 1024.0,
        "gib" | "gb" | "g" => 1024.0 * 1024.0 * 1024.0,
        "tib" | "tb" | "t" => 1024.0 * 1024.0 * 1024.0 * 1024.0,
        _ => 1.0,
    };
    (val * mult) as u64
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_pacman_qi_and_tags_aur() {
        let sample = r#"Name            : firefox
Version         : 135.0-1
Description     : Fast, Private & Safe Web Browser
URL             : https://www.mozilla.org/firefox/
Installed Size  : 245.50 MiB
Install Date    : Thu Dec 24 2026
Install Reason  : Explicitly installed

Name            : paru
Version         : 2.1.0-1
Description     : Feature packed AUR helper
URL             : https://github.com/morganamilo/paru
Installed Size  : 14.20 MiB
Install Date    : Thu Dec 24 2026
Install Reason  : Explicitly installed
"#;
        let mut foreign = HashSet::new();
        foreign.insert("paru".to_string());
        let pkgs = parse_pacman_qi(sample, &foreign, &HashMap::new());
        assert_eq!(pkgs.len(), 2);
        assert_eq!(pkgs[0].source, PackageSource::PacmanOfficial);
        assert!(pkgs[0].explicit);
        assert!(pkgs[0].size_bytes > 240 * 1024 * 1024);
        assert_eq!(pkgs[1].source, PackageSource::ArchAur);
    }

    #[test]
    fn parses_checkupdates_output() {
        let sample = "linux 6.12.5-1 -> 6.12.6-1\nmesa 26.3.2-1 -> 26.3.3-1\n";
        let ups = parse_pacman_update_lines(sample, PackageSource::PacmanOfficial, "Official");
        assert_eq!(ups.len(), 2);
        assert_eq!(ups[0].name, "linux");
        assert_eq!(ups[0].new_version, "6.12.6-1");
    }
}
