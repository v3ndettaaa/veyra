//! Read-only diagnostics. Unavailable probes are never counted as passes.
use crate::SystemSnapshot;
use crate::language_fonts::{Catalog, Saved};
use crate::printing::queues;
use crate::probe::probe;
use anyhow::{Context, Result};
use std::path::Path;
use veyra_core::{format_bytes, which};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Level {
    Critical,
    Warning,
    Healthy,
    Unknown,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Area {
    Services,
    Storage,
    Packages,
    Devices,
    Monitor,
    Network,
    Fonts,
    Printers,
    Applications,
    Startup,
    Appearance,
    Security,
    AppImages,
}
pub struct Check {
    pub name: &'static str,
    pub area: Area,
    pub level: Level,
    pub detail: String,
}
use Area::*;
use Level::*;

fn check(name: &'static str, area: Area, result: Result<(Level, String)>) -> Check {
    let (level, detail) = result.unwrap_or_else(|e| (Unknown, e.to_string()));
    Check {
        name,
        area,
        level,
        detail: detail
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .chars()
            .take(300)
            .collect(),
    }
}

fn system_services() -> Result<(Level, String)> {
    let data = probe(
        "systemctl",
        &[
            "--failed",
            "--type=service",
            "--no-legend",
            "--plain",
            "--no-pager",
        ],
        "6",
    )?;
    let failed: Vec<_> = data
        .lines()
        .filter_map(|line| line.split_whitespace().next())
        .collect();
    if failed.is_empty() {
        return Ok((Healthy, "No failed system units.".into()));
    }
    Ok((
        Warning,
        format!(
            "{} failed. Review their logs: {}",
            failed.len(),
            failed.join(", ")
        ),
    ))
}

fn boot() -> Result<(Level, String)> {
    let output = probe(
        "journalctl",
        &[
            "--quiet",
            "--boot=0",
            "--priority=crit",
            "--lines=20",
            "--no-pager",
            "--output=short",
        ],
        "6",
    )?;
    if output.trim().is_empty() {
        let sample = probe(
            "journalctl",
            &["--quiet", "--boot=0", "--lines=1", "--no-pager"],
            "5",
        )?;
        anyhow::ensure!(
            !sample.trim().is_empty(),
            "No readable journal for the current boot"
        );
        return Ok((
            Healthy,
            "No critical entries in the visible boot journal.".into(),
        ));
    }
    Ok((
        Warning,
        format!(
            "Critical events in this boot. Review journalctl -b -p crit ({} recent entries).",
            output.lines().count()
        ),
    ))
}

fn packages() -> Result<(Level, String)> {
    if Path::new("/var/lib/dpkg/status").exists() && which("dpkg").is_some() {
        let text = probe("dpkg", &["--audit"], "15")?;
        if !text.trim().is_empty() {
            return Ok((Warning, text));
        }
        return Ok((Healthy, "dpkg audit found no incomplete packages.".into()));
    }
    let (program, args) = if Path::new("/var/lib/pacman/local").exists() {
        ("pacman", &["-Dk"][..])
    } else if which("rpmdb").is_some() {
        ("rpmdb", &["--verifydb"][..])
    } else {
        anyhow::bail!("No supported local package database found")
    };
    match probe(program, args, "20") {
        Ok(_) => Ok((Healthy, format!("{program} database check passed."))),
        Err(e) if e.to_string().contains("missing") => Ok((Warning, e.to_string())),
        Err(e) => Err(e),
    }
}

fn fonts() -> Result<(Level, String)> {
    let catalog = Catalog::load()?;
    let saved = match Saved::load() {
        Ok(s) => s,
        Err(err) => return Ok((Warning, err.to_string())),
    };
    let missing = catalog.missing(&saved.active);
    if !missing.is_empty() {
        return Ok((
            Warning,
            format!("Choose replacements for {}", missing.join(", ")),
        ));
    }
    Ok((
        Healthy,
        format!(
            "{} families detected. {} language rules checked.",
            catalog.families.len(),
            saved.active.len()
        ),
    ))
}

fn printing() -> Result<(Level, String)> {
    let printers = queues()?;
    if printers.is_empty() {
        return Ok((Unknown, "No printers configured.".into()));
    }
    let paused: Vec<_> = printers
        .iter()
        .filter(|q| q.paused || q.accepting == Some(false))
        .map(|q| q.name.as_str())
        .collect();
    if !paused.is_empty() {
        return Ok((
            Warning,
            format!(
                "Paused or rejecting jobs: {}. Review queue status.",
                paused.join(", ")
            ),
        ));
    }
    Ok((
        Healthy,
        format!("CUPS reachable. Enabled queues: {}.", printers.len()),
    ))
}

fn space(snapshot: &SystemSnapshot) -> Result<(Level, String)> {
    let disk = snapshot
        .disks
        .iter()
        .filter(|d| d.total_bytes > 0)
        .max_by(|a, b| a.usage_percent().total_cmp(&b.usage_percent()))
        .context("No filesystem data")?;
    let used = disk.usage_percent();
    let level = if used >= 97. {
        Critical
    } else if used >= 90. {
        Warning
    } else {
        Healthy
    };
    Ok((
        level,
        format!(
            "{} is {:.1}% full · {} free",
            disk.mount_point,
            used,
            format_bytes(disk.available_bytes)
        ),
    ))
}

fn memory(snapshot: &SystemSnapshot) -> Result<(Level, String)> {
    anyhow::ensure!(snapshot.memory_total > 0, "Waiting for memory telemetry");
    let used = snapshot.memory_percent();
    Ok((
        if used >= 90. { Warning } else { Healthy },
        format!(
            "{used:.1}% in use · {} total",
            format_bytes(snapshot.memory_total)
        ),
    ))
}

fn temperature(snapshot: &SystemSnapshot) -> Result<(Level, String)> {
    let hottest = snapshot
        .sensors
        .iter()
        .filter(|s| s.temp_c.is_finite())
        .max_by_key(|s| {
            (
                s.critical_c
                    .is_some_and(|limit| limit > 0. && s.temp_c >= limit),
                s.temp_c as i32,
            )
        })
        .context("No readable temperature sensors")?;
    let state = if hottest
        .critical_c
        .is_some_and(|limit| limit > 0. && hottest.temp_c >= limit)
    {
        Critical
    } else if hottest.temp_c >= 90. {
        Warning
    } else {
        Healthy
    };
    Ok((
        state,
        format!("{} · {:.0} °C", hottest.label, hottest.temp_c),
    ))
}

fn firewall() -> Result<(Level, String)> {
    let (cmd, args) = if which("firewall-cmd").is_some() {
        ("firewall-cmd", &["--state"][..])
    } else if which("ufw").is_some() {
        ("ufw", &["status"][..])
    } else {
        anyhow::bail!("No UFW or firewalld client found")
    };
    let text = probe(cmd, args, "5")?;
    match text.lines().next() {
        Some("running" | "Status: active") => Ok((Healthy, format!("{cmd} reports active."))),
        Some("Status: inactive") => Ok((
            Warning,
            "UFW is inactive. Review your firewall policy.".into(),
        )),
        _ => anyhow::bail!("Could not determine firewall state"),
    }
}

fn network() -> Result<(Level, String)> {
    let state = probe("nmcli", &["-t", "-f", "STATE", "general"], "5")?;
    let level = if state.trim() == "connected" {
        Healthy
    } else {
        Warning
    };
    Ok((level, format!("NetworkManager: {}", state.trim())))
}

fn audio() -> Result<(Level, String)> {
    let data = probe("wpctl", &["get-volume", "@DEFAULT_AUDIO_SINK@"], "5")?;
    Ok((Healthy, format!("Default PipeWire output · {data}")))
}

// Only report unambiguous absolute launch paths. Never evaluate desktop Exec lines.
fn launcher_target(line: &str) -> Option<&Path> {
    let cmd = line.strip_prefix("Exec=")?.trim();
    let target = if let Some(quoted) = cmd.strip_prefix('"') {
        quoted.split_once('"')?.0
    } else {
        cmd.split_whitespace().next()?
    };
    let path = Path::new(target);
    (path.is_absolute() && !target.contains(['\\', '%', '$'])).then_some(path)
}

fn launchers() -> Result<(Level, String)> {
    let dir = dirs::data_dir()
        .context("No user data directory")?
        .join("applications");
    let mut broken = vec![];
    let mut count = 0;
    for entry in std::fs::read_dir(dir).context("No readable user applications directory")? {
        let path = entry?.path();
        if path.extension().is_none_or(|x| x != "desktop") || !path.is_file() {
            continue;
        }
        let Ok(src) = std::fs::read_to_string(&path) else {
            continue;
        };
        if let Some(target) = src.lines().find_map(launcher_target) {
            count += 1;
            if matches!(target.try_exists(), Ok(false)) {
                broken.push(
                    path.file_name()
                        .unwrap_or_default()
                        .to_string_lossy()
                        .to_string(),
                );
            }
        }
    }
    if count == 0 {
        return Ok((Unknown, "No absolute launcher paths to check.".into()));
    }
    if broken.is_empty() {
        return Ok((Healthy, format!("{count} absolute launcher paths exist.")));
    }
    Ok((
        Warning,
        format!(
            "Missing targets. Check mounts or reinstall: {}",
            broken.join(", ")
        ),
    ))
}

fn hyprland_config() -> Result<(Level, String)> {
    // Config errors can include command arguments. Keep them out of the diagnostic report.
    if crate::hyprland::has_config_errors()? {
        return Ok((Warning, "Hyprland reports config errors. Run hyprctl configerrors and review the files under Startup Apps → View sources.".into()));
    }
    let kind = match crate::hyprland::provider() {
        Some(crate::hyprland::Provider::Lua) => "Lua",
        Some(crate::hyprland::Provider::Hyprlang) => "Hyprlang",
        None => "Hyprland",
    };
    Ok((
        Healthy,
        format!("No errors reported for the running {kind} configuration."),
    ))
}

fn file_chooser_portal() -> Result<(Level, String)> {
    let data = probe(
        "gdbus",
        &[
            "introspect",
            "--session",
            "--dest",
            "org.freedesktop.portal.Desktop",
            "--object-path",
            "/org/freedesktop/portal/desktop",
        ],
        "4",
    )?;
    if data.contains("interface org.freedesktop.portal.FileChooser ") {
        Ok((
            Healthy,
            "The desktop portal offers a file chooser for wallpaper and backup selection.".into(),
        ))
    } else {
        Ok((Warning, "The desktop portal has no file chooser. Check the FileChooser backend in your portal configuration.".into()))
    }
}

fn quickshell_qt(version: &str) -> Result<(Level, String)> {
    let (runtime, build) = version
        .lines()
        .find_map(|line| line.trim().strip_prefix("Qt: "))
        .and_then(|line| line.strip_suffix(')'))
        .and_then(|line| line.split_once(" (built against "))
        .filter(|(runtime, build)| !runtime.is_empty() && !build.is_empty())
        .context("Quickshell did not report both Qt versions.")?;
    if runtime == build {
        Ok((
            Healthy,
            format!("Quickshell was built for the installed Qt version ({runtime})."),
        ))
    } else {
        Ok((
            Warning,
            format!(
                "Quickshell was built with Qt {build}. The system uses Qt {runtime}. Check for a matching Quickshell package if your shell is unstable."
            ),
        ))
    }
}

/// Session checks shared by System Health and the read-only command-line report.
pub fn hyprland_checks() -> Vec<Check> {
    if !veyra_core::distro::hyprland_session() {
        return Vec::new();
    }
    let mut checks = vec![
        check("Hyprland config", Startup, hyprland_config()),
        check("File chooser portal", Appearance, file_chooser_portal()),
    ];
    if veyra_core::distro::desktop_shells().is_some_and(|s| s.quickshell_running) {
        checks.push(check(
            "Quickshell and Qt",
            Packages,
            crate::probe::quickshell(&["--version", "--verbose"])
                .and_then(|version| quickshell_qt(&version)),
        ));
    }
    checks
}

pub fn scan(
    snapshot: &SystemSnapshot,
    duplicate_bytes: Option<u64>,
    cache_bytes: Option<u64>,
) -> Vec<Check> {
    let mut checks = vec![
        check("System services", Services, system_services()),
        check("Boot journal", Services, boot()),
        check("Package database", Packages, packages()),
        check("Disk space", Storage, space(snapshot)),
        check("Memory", Monitor, memory(snapshot)),
        check("Temperature", Monitor, temperature(snapshot)),
        check("Network", Network, network()),
        check("Audio output", Devices, audio()),
        check("Firewall", Security, firewall()),
        check("Language fonts", Fonts, fonts()),
        check("Print queues", Printers, printing()),
        check("User launchers", Applications, launchers()),
        check(
            "AppImage copies",
            AppImages,
            match duplicate_bytes {
                None => Ok((Unknown, "Waiting for the AppImage inventory.".into())),
                Some(duplicate_bytes) => Ok(if duplicate_bytes == 0 {
                    (
                        Healthy,
                        "No reclaimable duplicates in the latest inventory.".into(),
                    )
                } else {
                    (
                        Warning,
                        format!(
                            "Review {} in older copies before cleaning.",
                            format_bytes(duplicate_bytes)
                        ),
                    )
                }),
            },
        ),
    ];
    checks.extend(hyprland_checks());
    if let Some(size) = cache_bytes {
        let status = if size >= 2 * 1024 * 1024 * 1024 {
            Warning
        } else {
            Healthy
        };
        checks.push(check(
            "Caches",
            Storage,
            Ok((
                status,
                format!(
                    "{} in thumbnail and package caches at last inventory. Review before cleaning.",
                    format_bytes(size)
                ),
            )),
        ));
    }
    let battery = crate::devices::read_battery_snapshot();
    if battery.present {
        checks.push(check(
            "Battery capacity",
            Devices,
            battery
                .health_percent
                .map(|percent| {
                    (
                        if percent < 70. { Warning } else { Healthy },
                        format!("{percent:.0}% of design capacity"),
                    )
                })
                .context("Battery does not report design capacity"),
        ));
    }
    checks.sort_by_key(|c| c.level);
    checks
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn compares_quickshell_build_and_runtime_without_guessing() {
        let mismatch = "Quickshell: 0.3.2\nQt: 6.12.1 (built against 6.12.0)\n";
        assert_eq!(quickshell_qt(mismatch).unwrap().0, Warning);
        assert_eq!(
            quickshell_qt(&mismatch.replace("6.12.0", "6.12.1"))
                .unwrap()
                .0,
            Healthy
        );
        assert!(quickshell_qt("Qt: 6.12.1").is_err());
    }
    #[test]
    fn unavailable_is_not_healthy() {
        let result = check("Space", Storage, space(&SystemSnapshot::default()));
        assert_eq!(result.level, Unknown);
    }
    #[test]
    fn disk_thresholds() {
        let mut s = SystemSnapshot::default();
        for (used_bytes, level) in [(89, Healthy), (90, Warning), (97, Critical)] {
            s.disks = vec![crate::DiskSnapshot {
                mount_point: "/".into(),
                fs_type: "ext4".into(),
                name: "disk".into(),
                used_bytes,
                total_bytes: 100,
                available_bytes: 100 - used_bytes,
            }];
            assert_eq!(space(&s).unwrap().0, level);
        }
    }
    #[test]
    fn desktop_commands_are_not_executed() {
        assert_eq!(
            launcher_target("Exec=\"/some path/a\" %u"),
            Some(Path::new("/some path/a"))
        );
        assert!(launcher_target("Exec=env FOO=bar /missing").is_none());
        assert!(launcher_target("Exec=$HOME/test").is_none());
    }
}
