use anyhow::{Result, bail};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::path::PathBuf;
use veyra_core::run_capture;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ServiceScope {
    System,
    User,
}

impl ServiceScope {
    pub fn label(self) -> &'static str {
        match self {
            Self::System => "System",
            Self::User => "User",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SystemdUnit {
    pub name: String,
    pub scope: ServiceScope,
    pub load_state: String,
    pub active_state: String,
    pub sub_state: String,
    pub unit_file_state: String,
    pub description: String,
}

impl SystemdUnit {
    pub fn is_active(&self) -> bool {
        self.active_state == "active"
    }

    pub fn is_failed(&self) -> bool {
        self.active_state == "failed"
    }

    pub fn is_enabled(&self) -> bool {
        self.unit_file_state == "enabled"
    }
}

pub fn list_systemd_units(scope: ServiceScope) -> Vec<SystemdUnit> {
    let scope_args: &[&str] = match scope {
        ServiceScope::System => &[],
        ServiceScope::User => &["--user"],
    };

    // Query unit-file enabled states
    let mut file_states: HashMap<String, String> = HashMap::new();
    let mut uf_args = scope_args.to_vec();
    uf_args.extend([
        "list-unit-files",
        "--type=service",
        "--no-pager",
        "--plain",
        "--no-legend",
    ]);
    if let Ok(out) = run_capture("systemctl", &uf_args) {
        for line in out.stdout.lines() {
            let mut parts = line.split_whitespace();
            if let (Some(unit), Some(state)) = (parts.next(), parts.next()) {
                file_states.insert(unit.to_string(), state.to_string());
            }
        }
    }

    let mut args = scope_args.to_vec();
    args.extend([
        "list-units",
        "--type=service",
        "--all",
        "--no-pager",
        "--plain",
        "--no-legend",
    ]);

    let Ok(out) = run_capture("systemctl", &args) else {
        return Vec::new();
    };

    let mut units = Vec::new();
    for line in out.stdout.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let parts: Vec<&str> = trimmed.splitn(5, char::is_whitespace).collect();
        // Compact consecutive spaces manually
        let mut iter = trimmed.split_whitespace();
        let Some(name) = iter.next() else { continue };
        let Some(load_state) = iter.next() else {
            continue;
        };
        let Some(active_state) = iter.next() else {
            continue;
        };
        let Some(sub_state) = iter.next() else {
            continue;
        };
        let description = iter.collect::<Vec<_>>().join(" ");
        let _ = parts;

        let unit_file_state = file_states
            .get(name)
            .cloned()
            .unwrap_or_else(|| "static".to_string());

        units.push(SystemdUnit {
            name: name.to_string(),
            scope,
            load_state: load_state.to_string(),
            active_state: active_state.to_string(),
            sub_state: sub_state.to_string(),
            unit_file_state,
            description,
        });
    }

    units.sort_by(|a, b| {
        b.is_failed()
            .cmp(&a.is_failed())
            .then_with(|| b.is_active().cmp(&a.is_active()))
            .then_with(|| a.name.cmp(&b.name))
    });
    units
}

pub fn control_unit(name: &str, scope: ServiceScope, action: &str) -> Result<String> {
    if !matches!(
        action,
        "start" | "stop" | "restart" | "enable" | "disable" | "reload"
    ) {
        bail!("unsupported systemd action: {action}");
    }

    let out = match scope {
        ServiceScope::User => run_capture("systemctl", &["--user", action, name])?,
        ServiceScope::System => run_capture("pkexec", &["systemctl", action, name])?,
    };

    if out.success() {
        Ok(format!("{action} {name}: OK"))
    } else {
        let err = out.stderr.trim();
        bail!(
            "systemctl {action} {name} failed: {}",
            if err.is_empty() { "permission denied or error" } else { err }
        );
    }
}

pub fn fetch_unit_logs(name: &str, scope: ServiceScope, lines: usize) -> Vec<String> {
    let n_str = lines.to_string();
    let args: Vec<&str> = match scope {
        ServiceScope::User => vec!["--user", "-u", name, "-n", &n_str, "--no-pager"],
        ServiceScope::System => vec!["-u", name, "-n", &n_str, "--no-pager"],
    };

    match run_capture("journalctl", &args) {
        Ok(out) if !out.stdout.trim().is_empty() => out
            .stdout
            .lines()
            .map(String::from)
            .collect(),
        _ => vec!["No recent journal entries available for this unit.".to_string()],
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AutostartEntry {
    pub filename: String,
    pub name: String,
    pub comment: String,
    pub exec: String,
    pub enabled: bool,
    pub path: PathBuf,
    pub is_system_wide: bool,
}

pub fn list_autostart() -> Vec<AutostartEntry> {
    let mut map: BTreeMap<String, AutostartEntry> = BTreeMap::new();

    let system_dir = PathBuf::from("/etc/xdg/autostart");
    let user_dir = dirs::config_dir()
        .unwrap_or_else(|| PathBuf::from(".config"))
        .join("autostart");

    for (dir, is_sys) in [(&system_dir, true), (&user_dir, false)] {
        let Ok(entries) = fs::read_dir(dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().and_then(|e| e.to_str()) != Some("desktop") {
                continue;
            }
            let Some(fname) = path.file_name().and_then(|n| n.to_str()) else {
                continue;
            };
            let Ok(text) = fs::read_to_string(&path) else {
                continue;
            };

            let mut name = fname.trim_end_matches(".desktop").to_string();
            let mut comment = String::new();
            let mut exec = String::new();
            let mut hidden = false;
            let mut enabled = true;

            for raw in text.lines() {
                let line = raw.trim();
                if let Some((k, v)) = line.split_once('=') {
                    match k.trim() {
                        "Name" => name = v.trim().to_string(),
                        "Comment" => comment = v.trim().to_string(),
                        "Exec" => exec = v.trim().to_string(),
                        "Hidden" if v.trim().eq_ignore_ascii_case("true") => hidden = true,
                        "X-GNOME-Autostart-enabled"
                            if v.trim().eq_ignore_ascii_case("false") =>
                        {
                            enabled = false;
                        }
                        _ => {}
                    }
                }
            }

            map.insert(
                fname.to_string(),
                AutostartEntry {
                    filename: fname.to_string(),
                    name,
                    comment,
                    exec,
                    enabled: !hidden && enabled,
                    path,
                    is_system_wide: is_sys,
                },
            );
        }
    }

    map.into_values().collect()
}

pub fn toggle_autostart(entry: &AutostartEntry, enable: bool) -> Result<()> {
    let user_dir = dirs::config_dir()
        .unwrap_or_else(|| PathBuf::from(".config"))
        .join("autostart");
    fs::create_dir_all(&user_dir)?;
    let target = user_dir.join(&entry.filename);

    let source_text = if target.exists() {
        fs::read_to_string(&target)?
    } else if entry.path.exists() {
        fs::read_to_string(&entry.path)?
    } else {
        format!(
            "[Desktop Entry]\nType=Application\nName={}\nExec={}\n",
            entry.name, entry.exec
        )
    };

    let mut lines: Vec<String> = source_text
        .lines()
        .filter(|l| {
            !l.trim_start().starts_with("Hidden=")
                && !l.trim_start().starts_with("X-GNOME-Autostart-enabled=")
        })
        .map(String::from)
        .collect();
    lines.push(format!("Hidden={}", if enable { "false" } else { "true" }));
    lines.push(format!(
        "X-GNOME-Autostart-enabled={}",
        if enable { "true" } else { "false" }
    ));

    fs::write(&target, lines.join("\n") + "\n")?;
    Ok(())
}
