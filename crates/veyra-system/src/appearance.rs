//! Per-user GTK and wallpaper controls. All values are passed as separate arguments.
use crate::probe::probe;
use anyhow::{Context, Result, bail, ensure};
use std::{
    collections::BTreeSet,
    env, fs,
    path::{Path, PathBuf},
};
use url::Url;
use veyra_core::which;

const UI: &str = "org.gnome.desktop.interface";
const BG: &str = "org.gnome.desktop.background";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Gtk,
    Icons,
    Cursor,
    Scheme,
    Wallpaper,
}
use Kind::*;

impl Kind {
    pub fn name(self) -> &'static str {
        match self {
            Gtk => "GTK theme",
            Icons => "Icon theme",
            Cursor => "Cursor theme",
            Scheme => "Color preference",
            Wallpaper => "Wallpaper",
        }
    }
    fn key(self) -> &'static str {
        match self {
            Gtk => "gtk-theme",
            Icons => "icon-theme",
            Cursor => "cursor-theme",
            Scheme => "color-scheme",
            Wallpaper => "picture-uri",
        }
    }
    fn accepts(self, path: &Path) -> bool {
        match self {
            Gtk => ["gtk-3.0/gtk.css", "gtk-4.0/gtk.css", "gtk-2.0/gtkrc"]
                .iter()
                .any(|f| path.join(f).is_file()),
            Icons => path.join("index.theme").is_file(),
            Cursor => path.join("cursors").is_dir(),
            _ => false,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Preference {
    pub kind: Kind,
    pub current: String,
    pub choices: Vec<String>,
    pub backend: String,
    pub error: Option<String>,
}

fn choices(kind: Kind, roots: &[PathBuf]) -> Vec<String> {
    if kind == Scheme {
        return vec![
            "default".into(),
            "prefer-dark".into(),
            "prefer-light".into(),
        ];
    }
    let mut names = BTreeSet::new();
    for root in roots {
        for entry in fs::read_dir(root).into_iter().flatten().flatten() {
            if kind.accepts(&entry.path())
                && let Ok(name) = entry.file_name().into_string()
                && !name.starts_with(['.', '-'])
                && !name.contains(char::is_control)
            {
                names.insert(name);
            }
        }
    }
    if kind == Gtk {
        names.extend(["Adwaita".into(), "Adwaita-dark".into()]);
    }
    names.into_iter().collect()
}

fn installed(kind: Kind) -> Vec<String> {
    let dir = if kind == Gtk { "themes" } else { "icons" };
    let dirs = env::var_os("XDG_DATA_DIRS")
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "/usr/local/share:/usr/share".into());
    let mut roots: Vec<_> = env::split_paths(&dirs)
        .filter(|p| p.is_absolute())
        .map(|p| p.join(dir))
        .collect();
    if let Some(p) = dirs::data_local_dir() {
        roots.push(p.join(dir));
    }
    if let Some(p) = dirs::home_dir() {
        roots.push(p.join(format!(".{dir}")));
    }
    choices(kind, &roots)
}

fn get(schema: &str, key: &str) -> Result<String> {
    let val = probe("gsettings", &["get", schema, key], "3")?;
    Ok(val
        .trim()
        .trim_matches('\'')
        .replace("\\'", "'")
        .replace("\\\\", "\\"))
}
fn set(schema: &str, key: &str, value: &str) -> Result<()> {
    let quoted = format!("'{}'", value.replace('\\', "\\\\").replace('\'', "\\'"));
    probe("gsettings", &["set", schema, key, &quoted], "4")?;
    ensure!(
        get(schema, key)? == value,
        "The desktop did not save {key}. Check the session bus and settings permissions."
    );
    Ok(())
}

fn wallpaper_backend() -> &'static str {
    let desktop = env::var("XDG_CURRENT_DESKTOP")
        .unwrap_or_default()
        .to_lowercase();
    if desktop.contains("kde") {
        return "plasma-apply-wallpaperimage";
    }
    if desktop.contains("gnome") || desktop.contains("unity") || desktop.contains("budgie") {
        return "GNOME";
    }
    let mut active = Vec::new();
    for tool in ["awww", "swww"] {
        if probe(tool, &["query"], "2").is_ok() {
            active.push(tool);
        }
    }
    if veyra_core::distro::hyprland_session()
        && probe("hyprctl", &["hyprpaper", "listmonitors"], "2")
            .is_ok_and(|s| !s.trim().is_empty() && !s.contains("error"))
    {
        active.push("hyprpaper");
    }
    if active.len() > 1 {
        return "Multiple services";
    }
    if let Some(service) = active.first() {
        return service;
    }
    if desktop.contains("xfce") {
        return "Xfce";
    }
    ""
}
fn xfce_keys() -> Result<Vec<String>> {
    let list = probe("xfconf-query", &["-c", "xfce4-desktop", "-l"], "3")?;
    let keys: Vec<_> = list
        .lines()
        .filter(|k| k.starts_with("/backdrop/") && k.ends_with("/last-image"))
        .map(str::to_owned)
        .collect();
    ensure!(!keys.is_empty(), "No Xfce wallpaper properties available");
    Ok(keys)
}
fn background_keys() -> Result<Vec<&'static str>> {
    let mut keys = vec!["picture-uri"];
    if probe("gsettings", &["list-keys", BG], "3")?
        .lines()
        .any(|s| s == "picture-uri-dark")
    {
        keys.push("picture-uri-dark")
    }
    Ok(keys)
}
fn read(kind: Kind, backend: &str) -> Result<String> {
    if kind != Wallpaper {
        ensure!(
            probe("gsettings", &["writable", UI, kind.key()], "3")?.trim() == "true",
            "Locked by desktop policy"
        );
        return get(UI, kind.key());
    }
    match backend {
        "GNOME" => {
            let keys = background_keys()?;
            let dark = get(UI, "color-scheme").is_ok_and(|s| s == "prefer-dark");
            let uri = get(BG, if dark { keys.last().unwrap() } else { keys[0] })?;
            Ok(Url::parse(&uri)
                .ok()
                .and_then(|u| u.to_file_path().ok())
                .map(|p| p.display().to_string())
                .unwrap_or_default())
        }
        "Xfce" => Ok(probe(
            "xfconf-query",
            &["-c", "xfce4-desktop", "-p", &xfce_keys()?[0]],
            "3",
        )?
        .trim()
        .to_owned()),
        "plasma-apply-wallpaperimage" if which(backend).is_none() => {
            bail!("Install plasma-apply-wallpaperimage to change the background.")
        }
        "Multiple services" => {
            bail!("Multiple wallpaper services are running. Change the background in your shell.")
        }
        "" => bail!("Use GNOME, Plasma, Xfce or start awww, swww or hyprpaper on Wayland."),
        _ => Ok(String::new()),
    }
}
pub fn image_path(path: &Path) -> bool {
    path.extension().and_then(|s| s.to_str()).is_some_and(|s| {
        matches!(
            s.to_ascii_lowercase().as_str(),
            "png" | "jpeg" | "jpg" | "webp"
        )
    })
}

// Only browse dedicated wallpaper directories, never the user's photo library.
fn wallpaper_choices() -> Vec<String> {
    let mut paths = Vec::new();
    let mut packs = BTreeSet::new();
    for root in [
        dirs::picture_dir().map(|dir| dir.join("Wallpapers")),
        dirs::home_dir().map(|dir| dir.join("Wallpapers")),
        dirs::data_local_dir().map(|dir| dir.join("backgrounds")),
        Some(PathBuf::from("/usr/share/backgrounds")),
        Some(PathBuf::from("/usr/share/wallpapers")),
    ]
    .into_iter()
    .flatten()
    {
        for entry in walkdir::WalkDir::new(root)
            .max_depth(4)
            .sort_by_file_name()
            .into_iter()
            .take(500)
            .flatten()
        {
            if entry.file_type().is_file()
                && image_path(entry.path())
                && let Some(name) = entry.path().to_str()
                && !paths.iter().any(|p| p == name)
            {
                // KDE wallpaper packs contain many resolutions of one image.
                if let Some(pack) = entry
                    .path()
                    .ancestors()
                    .find(|p| p.ends_with("contents/images") || p.ends_with("contents/images_dark"))
                    && !packs.insert(pack.to_owned())
                {
                    continue;
                }
                paths.push(name.to_owned());
                if paths.len() == 6 {
                    return paths;
                }
            }
        }
    }
    paths
}

pub fn scan() -> Vec<Preference> {
    [Wallpaper, Scheme, Gtk, Icons, Cursor]
        .into_iter()
        .map(|kind| {
            let backend = if kind == Wallpaper {
                wallpaper_backend()
            } else {
                "GSettings"
            };
            let result = read(kind, backend).map(|current| {
                if kind == Wallpaper
                    && (!image_path(Path::new(&current)) || !Path::new(&current).is_file())
                {
                    String::new()
                } else {
                    current
                }
            });
            let error = result.as_ref().err().map(ToString::to_string);
            Preference {
                kind,
                current: result.unwrap_or_default(),
                choices: if kind == Wallpaper {
                    wallpaper_choices()
                } else {
                    installed(kind)
                },
                backend: backend.into(),
                error,
            }
        })
        .collect()
}
pub fn apply(kind: Kind, value: &str) -> Result<()> {
    if kind != Wallpaper {
        ensure!(
            installed(kind).iter().any(|v| v == value),
            "Theme no longer available. Refresh the list."
        );
        return set(UI, kind.key(), value);
    }
    let file = Path::new(value).canonicalize()?;
    ensure!(
        file.is_file() && image_path(&file),
        "Choose a PNG, JPEG or WebP image"
    );
    let path = file.to_str().context("Invalid wallpaper path")?;
    match wallpaper_backend() {
        "GNOME" => {
            let uri =
                Url::from_file_path(&file).map_err(|_| anyhow::anyhow!("Invalid image URI"))?;
            let old = get(BG, "picture-uri")?;
            for key in background_keys()? {
                if let Err(err) = set(BG, key, uri.as_str()) {
                    if key != "picture-uri" {
                        set(BG, "picture-uri", &old)?
                    }
                    return Err(err);
                }
            }
        }
        "Xfce" => {
            for key in xfce_keys()? {
                probe(
                    "xfconf-query",
                    &["-c", "xfce4-desktop", "-p", &key, "-s", path],
                    "4",
                )?;
            }
        }
        cmd @ ("awww" | "swww") => {
            probe(cmd, &["img", path], "15")?;
        }
        "plasma-apply-wallpaperimage" => {
            probe("plasma-apply-wallpaperimage", &[path], "10")?;
        }
        "hyprpaper" => {
            ensure!(
                !path.contains([',', '\n']),
                "hyprpaper requires a path without commas or line breaks"
            );
            let out = probe(
                "hyprctl",
                &["hyprpaper", "reload", &format!(",{path}")],
                "10",
            )?;
            ensure!(out.trim() == "ok", "hyprpaper: {out}");
        }
        _ => bail!("No supported wallpaper service is active"),
    }
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn separates_themes_and_skips_unrelated_entries() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        fs::create_dir_all(root.join("Pointer/cursors")).unwrap();
        fs::create_dir_all(root.join("Paper/gtk-3.0")).unwrap();
        fs::write(root.join("Paper/gtk-3.0/gtk.css"), "").unwrap();
        fs::create_dir(root.join("Line")).unwrap();
        fs::write(root.join("Line/index.theme"), "").unwrap();
        let roots = [root.to_owned(), root.to_owned()];
        assert_eq!(choices(Icons, &roots), ["Line"]);
        assert_eq!(choices(Cursor, &roots), ["Pointer"]);
        assert!(choices(Gtk, &roots).contains(&"Paper".to_owned()));
    }
}
