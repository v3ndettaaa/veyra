//! Review shell startup sources without evaluating commands. Writes are confined to
//! regular desktop entries in the user's XDG autostart directory.
use anyhow::{Context, Result, ensure};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeSet,
    env, fs,
    io::{Read, Write},
    path::{Path, PathBuf},
};
use tempfile::NamedTempFile;
use veyra_core::config::managed_path;

mod hypr;

#[derive(Clone, Debug, PartialEq)]
pub enum Source {
    System,
    User,
    Added,
    Candidate,
    Hyprland,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    pub name: String,
    pub source: Source,
    pub path: PathBuf,
    pub enabled: bool,
    pub detail: String,
    pub protected: bool,
    id: String,
    hash: String,
    command: String,
}
#[derive(Default)]
pub struct Inventory {
    pub entries: Vec<Item>,
    pub apps: Vec<Item>,
    pub files: Vec<PathBuf>,
    pub profiles: Vec<String>,
    pub warnings: Vec<String>,
    pub shell: Option<String>,
    pub blocked: bool,
}
fn text(path: &Path) -> Option<String> {
    let m = fs::metadata(path).ok()?;
    const LIMIT: u64 = 1024 * 1024;
    if !m.is_file() || m.len() > LIMIT {
        return None;
    }
    let mut data = String::new();
    fs::File::open(path)
        .ok()?
        .take(LIMIT + 1)
        .read_to_string(&mut data)
        .ok()?;
    (data.len() as u64 <= LIMIT).then_some(data)
}
fn key<'a>(data: &'a str, k: &str) -> Option<&'a str> {
    data.lines()
        .map(str::trim)
        .skip_while(|s| *s != "[Desktop Entry]")
        .skip(1)
        .take_while(|s| !s.starts_with('['))
        .filter_map(|s| s.split_once('='))
        .find(|(name, _)| name.trim() == k)
        .map(|(_, v)| v.trim())
}
fn enabled(s: &str) -> bool {
    key(s, "Hidden") != Some("true") && key(s, "X-GNOME-Autostart-enabled") != Some("false")
}
fn digest(s: &str) -> String {
    hex::encode(Sha256::digest(s.as_bytes()))
}
const MARK: &str = "# Veyra startup ";
fn owned(data: &str) -> bool {
    data.split_once('\n')
        .is_some_and(|(line, body)| line.strip_prefix(MARK) == Some(&digest(body)))
}
fn rewrite(data: &str, on: bool, managed: bool) -> Result<String> {
    let data = if owned(data) {
        data.split_once('\n').unwrap().1
    } else {
        data
    };
    ensure!(
        data.lines()
            .filter(|s| s.trim() == "[Desktop Entry]")
            .count()
            == 1,
        "Invalid desktop entry"
    );
    let mut body = String::new();
    let mut main = false;
    for line in data.lines() {
        if line.trim().starts_with('[') {
            main = line.trim() == "[Desktop Entry]";
        }
        if main
            && line
                .split_once('=')
                .is_some_and(|(k, _)| matches!(k.trim(), "Hidden" | "X-GNOME-Autostart-enabled"))
        {
            continue;
        }
        body.push_str(line);
        body.push('\n');
        if line.trim() == "[Desktop Entry]" {
            body.push_str(&format!("Hidden={}\nX-GNOME-Autostart-enabled={on}\n", !on));
        }
    }
    Ok(if managed {
        format!("{MARK}{}\n{body}", digest(&body))
    } else {
        body
    })
}
fn command_args(mut words: &[String]) -> &[String] {
    while let Some(first) = words.first() {
        if matches!(
            first.as_str(),
            "env" | "/usr/bin/env" | "exec" | "--" | "silent"
        ) || first.split_once('=').is_some_and(|(k, _)| {
            !k.is_empty() && k.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_')
        }) {
            words = &words[1..];
        } else if first == "uwsm" && words.get(1).is_some_and(|s| s == "app") {
            words = &words[2..];
        } else {
            break;
        }
    }
    words
}
fn command_name(words: &[String]) -> String {
    let Some(first) = words.first() else {
        return String::new();
    };
    let binary = Path::new(first)
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("");
    if binary == "flatpak" {
        return words
            .iter()
            .skip(1)
            .find(|v| *v != "run" && !v.starts_with('-'))
            .cloned()
            .unwrap_or_else(|| "flatpak".into());
    }
    binary.to_owned()
}
fn shell_owned(cmd: &str) -> bool {
    let lower = cmd.to_ascii_lowercase();
    [
        "serpantinum",
        "quickshell",
        "noctalia",
        "dankmaterialshell",
        "waybar",
        "hyprpanel",
        "hypridle",
        "hyprlock",
        "hyprpaper",
        "hyprpolkitagent",
        "xdg-desktop-portal",
        "caelestia",
        "kanshi",
        "nwg-displays",
        "swayidle",
        "swww-daemon",
        "awww-daemon",
        "hyprsunset",
        "at-spi",
        "org.a11y",
        "hyprlauncher",
        "xdg-autostart",
        "gnome-keyring",
        "xfsettingsd",
        "hyprland-session",
        "/dotfiles/",
        "/.dotfiles/",
        "polkit",
        "/hypr/",
    ]
    .iter()
    .any(|name| lower.contains(name))
        || lower
            .split(|ch: char| !ch.is_ascii_alphanumeric() && ch != '-')
            .any(|word| matches!(word, "qs" | "dms" | "ags" | "eww" | "hyprland" | "dex"))
}
fn entry(path: &Path, mut source: Source, desktop: &str) -> Option<Item> {
    let id = path.file_name()?.to_str()?.to_owned();
    if !id.ends_with(".desktop") {
        return None;
    }
    let data = text(path)?;
    let k = |name: &str| key(&data, name);
    let exec = k("Exec").unwrap_or_default();
    let words = shell_words::split(exec).unwrap_or_default();
    let command = command_name(command_args(&words));
    let candidate = source == Source::Candidate;
    if candidate
        && (k("Type") != Some("Application")
            || k("NoDisplay") == Some("true")
            || !enabled(&data)
            || command.is_empty()
            || shell_owned(exec))
    {
        return None;
    }
    let matches_desktop = |v: &str| {
        v.split(';')
            .filter(|s| !s.is_empty())
            .any(|s| desktop.split(':').any(|d| s.eq_ignore_ascii_case(d)))
    };
    let excluded = k("OnlyShowIn").is_some_and(|v| !matches_desktop(v))
        || k("NotShowIn").is_some_and(matches_desktop);
    if candidate && excluded {
        return None;
    }
    if source == Source::User && owned(&data) {
        source = Source::Added
    }
    let reason = if matches!(source, Source::User | Source::Added)
        && (managed_path(path) || (source == Source::User && data.starts_with(MARK)))
    {
        "Linked or externally managed"
    } else if shell_owned(exec) || shell_owned(&id) {
        "Desktop component"
    } else if excluded {
        "For another desktop"
    } else if command.is_empty() {
        "No launch command"
    } else if k("TryExec").is_some_and(|cmd| veyra_core::which(cmd).is_none()) {
        "Executable missing"
    } else {
        ""
    };
    if candidate && !reason.is_empty() {
        return None;
    }
    let label = match source {
        Source::System => "System default",
        Source::User => "User entry",
        Source::Added => "Added in Veyra",
        _ => "Installed app",
    };
    Some(Item {
        name: k("Name").unwrap_or(&id).to_owned(),
        enabled: enabled(&data),
        path: path.into(),
        source,
        id,
        protected: !reason.is_empty(),
        detail: if reason.is_empty() {
            format!("{label}  ·  {command}")
        } else {
            format!("{reason}  ·  Read only")
        },
        command,
        hash: digest(&data),
    })
}

fn config_paths(config: &Path) -> Vec<PathBuf> {
    let mut v = vec![config.to_owned()];
    let dirs = env::var_os("XDG_CONFIG_DIRS")
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "/etc/xdg".into());
    v.extend(env::split_paths(&dirs).filter(|p| p.is_absolute()));
    v
}
pub fn scan() -> Result<Inventory> {
    let config = dirs::config_dir().context("No config directory")?;
    let mut inv = Inventory {
        shell: veyra_core::distro::detect_desktop_shell(),
        ..Default::default()
    };
    for (label, path) in [
        ("Serpantinum", "serpantinum"),
        ("Serpantinum", "quickshell/serpantinum"),
        ("HyDE", "hyde"),
        ("ML4W", "ml4w"),
        ("end-4", "quickshell/ii"),
        ("Caelestia", "caelestia"),
        ("Noctalia", "noctalia"),
        ("Noctalia", "quickshell/noctalia-shell"),
        ("Caelestia", "quickshell/caelestia"),
        ("DMS", "quickshell/dms"),
        ("Omarchy", "omarchy"),
        ("DMS", "DankMaterialShell"),
        ("Hyprpanel", "hyprpanel"),
        ("Waybar", "waybar"),
    ] {
        if config.join(path).is_dir() && !inv.profiles.iter().any(|v| v == label) {
            inv.profiles.push(label.into());
        }
    }
    if dirs::data_local_dir().is_some_and(|d| d.join("serpantinum/current").exists())
        && !inv.profiles.iter().any(|v| v == "Serpantinum")
    {
        inv.profiles.push("Serpantinum".into())
    }
    if veyra_core::distro::hyprland_session() {
        let (file, provider) = crate::hyprland::active_config(&config);
        let dex = hypr::inspect(&file, provider, &config, &mut inv);
        if crate::hyprland::has_config_errors().unwrap_or(false) {
            inv.warnings.push("Hyprland reports config errors. Some commands shown here may not run. Check hyprctl configerrors.".into());
        }
        let systemd = crate::probe::probe(
            "systemctl",
            &["--user", "is-active", "xdg-desktop-autostart.target"],
            "2",
        )
        .is_ok_and(|v| v.trim() == "active");
        inv.warnings.push(match (systemd, dex) {
            (true, true) => "Both systemd XDG autostart and a dex startup command were detected. Check for duplicate launches.",
            (true, _) => "The systemd XDG autostart target is active.",
            (_, true) => "Your Hyprland config includes a dex autostart command.",
            _ => "No XDG autostart runner detected. Saved login apps may not start. Check your session scripts before adding a runner.",
        }.into());
    }
    let desktop = env::var("XDG_CURRENT_DESKTOP").unwrap_or_default();
    let blocked = managed_path(&config.join("autostart"));
    inv.blocked = blocked;
    if blocked {
        inv.warnings.push(
            "Your autostart folder is linked or version controlled. Changes are disabled.".into(),
        )
    }
    let mut ids = BTreeSet::new();
    let mut cmds = BTreeSet::new();
    for (i, base) in config_paths(&config).iter().enumerate() {
        for file in fs::read_dir(base.join("autostart"))
            .into_iter()
            .flatten()
            .flatten()
        {
            let path = file.path();
            if !ids.insert(file.file_name()) {
                continue;
            }
            if let Some(mut item) = entry(
                &path,
                if i == 0 { Source::User } else { Source::System },
                &desktop,
            ) {
                if blocked {
                    item.protected = true
                }

                inv.entries.push(item);
            }
        }
    }
    let hypr_commands: BTreeSet<_> = inv
        .entries
        .iter()
        .filter(|item| item.source == Source::Hyprland)
        .map(|item| item.command.clone())
        .collect();
    let enabled: BTreeSet<_> = inv
        .entries
        .iter()
        .filter(|item| item.enabled)
        .map(|item| item.command.clone())
        .collect();
    for item in &mut inv.entries {
        if !item.protected && !item.enabled && enabled.contains(&item.command) {
            item.protected = true;
            item.detail = "Another startup source already launches this app".into();
        } else if !item.protected && item.enabled && hypr_commands.contains(&item.command) {
            item.detail =
                "Also launched by Hyprland. Disabling this entry only affects XDG autostart."
                    .into();
        }
        cmds.insert(item.command.clone());
    }
    if !blocked {
        let mut folders = crate::defaults::standard_application_dirs();
        if let Some(data) = env::var_os("XDG_DATA_DIRS") {
            folders.extend(
                env::split_paths(&data)
                    .filter(|p| p.is_absolute())
                    .map(|p| (p.join("applications"), "XDG")),
            );
        }
        let mut visited = BTreeSet::new();
        for (dir, _) in folders {
            if !visited.insert(dir.clone()) {
                continue;
            }
            for file in fs::read_dir(dir).into_iter().flatten().flatten() {
                if !ids.insert(file.file_name()) {
                    continue;
                }
                if let Some(item) = entry(&file.path(), Source::Candidate, &desktop)
                    && !cmds.contains(&item.command)
                {
                    inv.apps.push(item);
                }
            }
        }
    }
    inv.apps.sort_by_key(|v| v.name.to_lowercase());
    inv.entries
        .sort_by_key(|v| (v.protected, v.name.to_lowercase()));
    Ok(inv)
}
#[derive(Clone, Copy, Debug)]
pub enum Action {
    Add,
    Enable,
    Disable,
    Remove,
}
impl Action {
    pub fn label(self) -> &'static str {
        match self {
            Self::Add => "Add",
            Self::Enable => "Enable",
            Self::Disable => "Disable",
            Self::Remove => "Remove",
        }
    }
}
pub fn change(item: &Item, action: Action) -> Result<()> {
    ensure!(
        !item.protected && item.source != Source::Hyprland,
        "Managed startup entry"
    );
    let base = dirs::config_dir()
        .context("No config directory")?
        .join("autostart");
    ensure!(!managed_path(&base), "Managed autostart folder");
    fs::create_dir_all(&base)?;
    let lock = fs::File::open(&base)?;
    rustix::fs::flock(&lock, rustix::fs::FlockOperation::NonBlockingLockExclusive)?;
    let fresh = scan()?;
    ensure!(
        fresh.apps.iter().chain(&fresh.entries).any(|v| v == item),
        "Entry changed or managed externally. Refresh first."
    );
    let path = base.join(&item.id);
    let data = text(&item.path).context("Desktop entry missing")?;
    ensure!(
        digest(&data) == item.hash && !path.is_symlink(),
        "Entry changed. Refresh first."
    );
    let local = item.path == path;
    ensure!(!managed_path(&path), "Managed startup entry");
    if matches!(action, Action::Remove) {
        ensure!(
            local && owned(&data),
            "Only entries created by Veyra can be removed"
        );
        return Ok(fs::remove_file(path)?);
    }
    ensure!(
        matches!(action, Action::Add) == (item.source == Source::Candidate),
        "Invalid startup action"
    );
    let body = rewrite(
        &data,
        !matches!(action, Action::Disable),
        matches!(item.source, Source::Added | Source::Candidate),
    )?;
    let mut tmp = NamedTempFile::new_in(&base)?;
    tmp.write_all(body.as_bytes())?;
    tmp.as_file().sync_all()?;
    if local {
        tmp.persist(path)?;
    } else {
        tmp.persist_noclobber(path)?;
    }
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn preserves_action_groups_and_ownership() {
        let original = "[Desktop Entry]\nName=Test\nExec=demo\n[Desktop Action Alt]\nExec=other\nHidden=false\n";
        let data = rewrite(original, false, true).unwrap();
        assert!(!enabled(&data));
        assert!(owned(&data));
        assert!(data.ends_with("Exec=other\nHidden=false\n"));
        assert_eq!(key(&data, "Exec"), Some("demo"));
        assert!(!owned(&data.replace("Test", "Edited")));
        assert!(enabled(&rewrite(&data, true, true).unwrap()));
    }
    #[test]
    fn dotfiles_and_shell_entries_are_read_only() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("app.desktop");
        let link = dir.path().join("link.desktop");
        let data = rewrite("[Desktop Entry]\nName=Notes\nExec=notes\n", true, true).unwrap();
        fs::write(&file, data).unwrap();
        std::os::unix::fs::symlink(&file, &link).unwrap();
        assert!(!entry(&file, Source::User, "Hyprland").unwrap().protected);
        assert!(entry(&link, Source::User, "Hyprland").unwrap().protected);
        fs::write(dir.path().join(".git"), "gitdir: elsewhere").unwrap();
        assert!(entry(&file, Source::User, "Hyprland").unwrap().protected);
        assert!(shell_owned("sh -c 'qs -c custom'"));
        assert!(shell_owned("env X=yes /opt/serpantinum/start"));
    }
    #[test]
    fn reads_includes_once_without_running_them() {
        let d = tempfile::tempdir().unwrap();
        let file = d.path().join("hyprland.conf");
        fs::write(&file,"$dir = .\nsource = $dir/part*.conf\nexec-once = [workspace 1 silent] firefox --private-window").unwrap();
        fs::write(
            d.path().join("part.conf"),
            "source = hyprland.conf\nexec-once = qs -c serpantinum",
        )
        .unwrap();
        let mut inv = Inventory::default();
        hypr::inspect(
            &file,
            crate::hyprland::Provider::Hyprlang,
            d.path(),
            &mut inv,
        );
        assert_eq!(inv.files.len(), 2);
        assert_eq!(inv.entries[1].name, "firefox");
        assert_eq!(inv.entries[0].name, "Serpantinum  ·  qs");
        assert!(inv.entries.iter().all(|v| v.protected));
        assert!(change(&inv.entries[0], Action::Disable).is_err());
    }
}
