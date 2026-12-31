use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use veyra_core::{IconResolver, run_capture};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum DefaultAppCategory {
    WebBrowser,
    FileManager,
    PdfViewer,
    ImageViewer,
    VideoPlayer,
    AudioPlayer,
    TextEditor,
    ArchiveManager,
    EmailClient,
}

impl DefaultAppCategory {
    pub const ALL: [Self; 9] = [
        Self::WebBrowser,
        Self::FileManager,
        Self::PdfViewer,
        Self::ImageViewer,
        Self::VideoPlayer,
        Self::AudioPlayer,
        Self::TextEditor,
        Self::ArchiveManager,
        Self::EmailClient,
    ];

    pub fn id(self) -> &'static str {
        match self {
            Self::WebBrowser => "web-browser",
            Self::FileManager => "file-manager",
            Self::PdfViewer => "pdf-viewer",
            Self::ImageViewer => "image-viewer",
            Self::VideoPlayer => "video-player",
            Self::AudioPlayer => "audio-player",
            Self::TextEditor => "text-editor",
            Self::ArchiveManager => "archive-manager",
            Self::EmailClient => "email-client",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::WebBrowser => "Web browser",
            Self::FileManager => "File manager",
            Self::PdfViewer => "PDF viewer",
            Self::ImageViewer => "Image viewer",
            Self::VideoPlayer => "Video player",
            Self::AudioPlayer => "Music & audio",
            Self::TextEditor => "Text & code editor",
            Self::ArchiveManager => "Archive manager",
            Self::EmailClient => "Email client",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            Self::WebBrowser => "Opens web links (http, https) and local HTML pages.",
            Self::FileManager => "Opens folders and mounted drives from apps and desktop.",
            Self::PdfViewer => "Opens .pdf documents and manuals.",
            Self::ImageViewer => "Opens PNG, JPEG, WebP, GIF, and SVG images.",
            Self::VideoPlayer => "Opens MP4, MKV, WebM, and MOV video files.",
            Self::AudioPlayer => "Opens MP3, FLAC, OGG, WAV, and M4A audio files.",
            Self::TextEditor => "Opens plain text, Markdown, JSON, and shell scripts.",
            Self::ArchiveManager => "Opens ZIP, TAR, GZ, 7Z, and RAR archives.",
            Self::EmailClient => "Handles mailto: email links.",
        }
    }

    pub fn primary_mime(self) -> &'static str {
        self.mimes()[0]
    }

    pub fn mimes(self) -> &'static [&'static str] {
        match self {
            Self::WebBrowser => &[
                "x-scheme-handler/http",
                "x-scheme-handler/https",
                "text/html",
                "application/xhtml+xml",
            ],
            Self::FileManager => &["inode/directory"],
            Self::PdfViewer => &["application/pdf"],
            Self::ImageViewer => &[
                "image/png",
                "image/jpeg",
                "image/webp",
                "image/gif",
                "image/svg+xml",
            ],
            Self::VideoPlayer => &[
                "video/mp4",
                "video/x-matroska",
                "video/webm",
                "video/quicktime",
            ],
            Self::AudioPlayer => &[
                "audio/mpeg",
                "audio/flac",
                "audio/ogg",
                "audio/wav",
                "audio/x-wav",
                "audio/mp4",
            ],
            Self::TextEditor => &[
                "text/plain",
                "text/markdown",
                "application/json",
                "text/x-shellscript",
            ],
            Self::ArchiveManager => &[
                "application/zip",
                "application/x-tar",
                "application/gzip",
                "application/x-7z-compressed",
                "application/vnd.rar",
            ],
            Self::EmailClient => &["x-scheme-handler/mailto"],
        }
    }

    fn fallback_xdg_categories(self) -> &'static [&'static str] {
        match self {
            Self::WebBrowser => &["WebBrowser"],
            Self::FileManager => &["FileManager"],
            Self::PdfViewer => &[],
            Self::ImageViewer => &[],
            Self::VideoPlayer => &["Video", "Player"],
            Self::AudioPlayer => &["Audio", "Music"],
            Self::TextEditor => &["TextEditor"],
            Self::ArchiveManager => &["Archiving", "Compression"],
            Self::EmailClient => &["Email"],
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DesktopAppCandidate {
    pub desktop_id: String,
    pub name: String,
    pub source_label: String,
    pub icon_path: Option<PathBuf>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DefaultAppSlot {
    pub category: DefaultAppCategory,
    pub current_desktop_id: Option<String>,
    pub current_name: Option<String>,
    pub current_icon: Option<PathBuf>,
    pub candidates: Vec<DesktopAppCandidate>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct DefaultAppsSnapshot {
    pub slots: Vec<DefaultAppSlot>,
    pub xdg_mime_available: bool,
    pub mimeapps_path: PathBuf,
}

#[derive(Debug, Clone)]
struct ParsedDesktopEntry {
    desktop_id: String,
    name: String,
    source_label: String,
    icon_spec: Option<String>,
    mime_types: HashSet<String>,
    categories: HashSet<String>,
    no_display: bool,
    hidden: bool,
}

pub fn mimeapps_list_path() -> PathBuf {
    dirs::config_dir()
        .unwrap_or_else(|| PathBuf::from("/tmp"))
        .join("mimeapps.list")
}

pub fn load_default_apps_snapshot() -> DefaultAppsSnapshot {
    let xdg_mime_available = veyra_core::which("xdg-mime").is_some();
    let mimeapps_path = mimeapps_list_path();
    let dirs = standard_application_dirs();
    let resolver = IconResolver::build();
    let entries = scan_desktop_entries(&dirs);
    let mimeapps_defaults = read_mimeapps_defaults(&mimeapps_path);

    build_snapshot_from_entries(
        &entries,
        &resolver,
        xdg_mime_available,
        &mimeapps_path,
        &mimeapps_defaults,
        |mime| query_current_default_live(mime, xdg_mime_available, &mimeapps_defaults),
    )
}

pub fn set_default_app(category: DefaultAppCategory, desktop_id: &str) -> Result<String> {
    let clean_id = desktop_id.trim();
    if clean_id.is_empty()
        || !clean_id.ends_with(".desktop")
        || clean_id.contains('/')
        || clean_id.contains('\\')
        || clean_id.contains("..")
    {
        bail!("Invalid desktop application identifier: {clean_id}");
    }

    if veyra_core::config::managed_path(&mimeapps_list_path()) {
        bail!("The default applications file is linked or version controlled. Edit your dotfiles directly.");
    }
    if veyra_core::which("xdg-mime").is_some() {
        let mut args: Vec<&str> = vec!["default", clean_id];
        args.extend_from_slice(category.mimes());
        let out = run_capture("xdg-mime", &args)
            .context("Failed to invoke xdg-mime to update default application")?;
        if !out.success() {
            bail!(
                "xdg-mime failed: {}",
                if out.stderr.trim().is_empty() {
                    out.stdout.trim()
                } else {
                    out.stderr.trim()
                }
            );
        }
    } else {
        update_mimeapps_file(&mimeapps_list_path(), category.mimes(), clean_id)?;
    }

    Ok(format!("Updated {} default to {}", category.label(), clean_id))
}

pub(crate) fn standard_application_dirs() -> Vec<(PathBuf, &'static str)> {
    let mut dirs = Vec::new();
    if let Some(data) = dirs::data_local_dir() {
        dirs.push((data.join("applications"), "User"));
        dirs.push((data.join("flatpak/exports/share/applications"), "Flatpak"));
    }
    dirs.push((
        PathBuf::from("/var/lib/flatpak/exports/share/applications"),
        "Flatpak",
    ));
    dirs.push((PathBuf::from("/usr/local/share/applications"), "System"));
    dirs.push((PathBuf::from("/usr/share/applications"), "System"));
    dirs
}

fn scan_desktop_entries(dirs: &[(PathBuf, &'static str)]) -> HashMap<String, ParsedDesktopEntry> {
    let mut map: HashMap<String, ParsedDesktopEntry> = HashMap::new();
    for (dir, source_label) in dirs {
        let Ok(read_dir) = fs::read_dir(dir) else {
            continue;
        };
        for entry in read_dir.flatten() {
            let path = entry.path();
            if path.extension().and_then(|e| e.to_str()) != Some("desktop") || !path.is_file() {
                continue;
            }
            let Some(file_name) = path.file_name().and_then(|s| s.to_str()) else {
                continue;
            };
            if map.contains_key(file_name) {
                continue;
            }
            let Ok(content) = fs::read_to_string(&path) else {
                continue;
            };
            if let Some(parsed) = parse_desktop_entry(file_name, source_label, &content) {
                map.insert(file_name.to_string(), parsed);
            }
        }
    }
    map
}

fn parse_desktop_entry(
    desktop_id: &str,
    source_label: &str,
    content: &str,
) -> Option<ParsedDesktopEntry> {
    let mut in_entry = false;
    let mut entry_type: Option<String> = None;
    let mut name: Option<String> = None;
    let mut icon_spec: Option<String> = None;
    let mut mime_types = HashSet::new();
    let mut categories = HashSet::new();
    let mut no_display = false;
    let mut hidden = false;

    for raw_line in content.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if line.starts_with('[') && line.ends_with(']') {
            if line == "[Desktop Entry]" {
                in_entry = true;
            } else if in_entry {
                // Stop once we enter [Desktop Action ...] or any other section
                break;
            }
            continue;
        }
        if !in_entry {
            continue;
        }
        let Some((key, val)) = line.split_once('=') else {
            continue;
        };
        let key = key.trim();
        let val = val.trim();
        match key {
            "Type" => entry_type = Some(val.to_string()),
            "Name" => {
                if name.is_none() && !val.is_empty() {
                    name = Some(val.to_string());
                }
            }
            "Icon" => {
                if !val.is_empty() {
                    icon_spec = Some(val.to_string());
                }
            }
            "MimeType" => {
                for m in val.split(';').map(str::trim).filter(|s| !s.is_empty()) {
                    mime_types.insert(m.to_ascii_lowercase());
                }
            }
            "Categories" => {
                for c in val.split(';').map(str::trim).filter(|s| !s.is_empty()) {
                    categories.insert(c.to_string());
                }
            }
            "NoDisplay" => no_display = val.eq_ignore_ascii_case("true"),
            "Hidden" => hidden = val.eq_ignore_ascii_case("true"),
            _ => {}
        }
    }

    if let Some(ref t) = entry_type
        && t != "Application"
    {
        return None;
    }

    let name = name.unwrap_or_else(|| desktop_id.trim_end_matches(".desktop").to_string());

    Some(ParsedDesktopEntry {
        desktop_id: desktop_id.to_string(),
        name,
        source_label: source_label.to_string(),
        icon_spec,
        mime_types,
        categories,
        no_display,
        hidden,
    })
}

fn read_mimeapps_defaults(path: &Path) -> HashMap<String, String> {
    let mut map = HashMap::new();
    let Ok(content) = fs::read_to_string(path) else {
        return map;
    };
    let mut in_defaults = false;
    for raw in content.lines() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if line.starts_with('[') && line.ends_with(']') {
            in_defaults = line == "[Default Applications]";
            continue;
        }
        if !in_defaults {
            continue;
        }
        if let Some((mime, rhs)) = line.split_once('=')
            && let Some(first) = rhs.split(';').map(str::trim).find(|s| !s.is_empty())
        {
            map.insert(mime.trim().to_ascii_lowercase(), first.to_string());
        }
    }
    map
}

fn query_current_default_live(
    mime: &str,
    xdg_mime_available: bool,
    mimeapps_defaults: &HashMap<String, String>,
) -> Option<String> {
    if xdg_mime_available
        && let Ok(out) = run_capture("xdg-mime", &["query", "default", mime])
        && out.success()
    {
        let trimmed = out.stdout.trim();
        if !trimmed.is_empty() {
            return Some(trimmed.to_string());
        }
    }
    mimeapps_defaults.get(&mime.to_ascii_lowercase()).cloned()
}

fn build_snapshot_from_entries<F>(
    entries: &HashMap<String, ParsedDesktopEntry>,
    resolver: &IconResolver,
    xdg_mime_available: bool,
    mimeapps_path: &Path,
    _mimeapps_defaults: &HashMap<String, String>,
    mut query_default: F,
) -> DefaultAppsSnapshot
where
    F: FnMut(&str) -> Option<String>,
{
    let mut slots = Vec::with_capacity(DefaultAppCategory::ALL.len());

    for category in DefaultAppCategory::ALL {
        let current_id = query_default(category.primary_mime());
        let target_mimes = category.mimes();
        let fallback_cats = category.fallback_xdg_categories();

        let mut candidates: Vec<DesktopAppCandidate> = Vec::new();
        for entry in entries.values() {
            let is_current = current_id.as_deref() == Some(entry.desktop_id.as_str());
            if (entry.no_display || entry.hidden) && !is_current {
                continue;
            }

            let mime_match = target_mimes.iter().any(|m| entry.mime_types.contains(*m));
            let cat_match = !fallback_cats.is_empty()
                && fallback_cats.iter().any(|c| entry.categories.contains(*c))
                && !entry.mime_types.is_empty();

            if mime_match || cat_match || is_current {
                let icon_path = entry
                    .icon_spec
                    .as_deref()
                    .and_then(|spec| resolver.resolve(spec));
                candidates.push(DesktopAppCandidate {
                    desktop_id: entry.desktop_id.clone(),
                    name: entry.name.clone(),
                    source_label: entry.source_label.clone(),
                    icon_path,
                });
            }
        }

        // Sort: active default first, then case-insensitive name, then desktop_id
        candidates.sort_by(|a, b| {
            let a_cur = current_id.as_deref() == Some(a.desktop_id.as_str());
            let b_cur = current_id.as_deref() == Some(b.desktop_id.as_str());
            b_cur
                .cmp(&a_cur)
                .then_with(|| {
                    a.name
                        .to_ascii_lowercase()
                        .cmp(&b.name.to_ascii_lowercase())
                })
                .then_with(|| a.desktop_id.cmp(&b.desktop_id))
        });

        let (current_name, current_icon) = current_id
            .as_deref()
            .and_then(|cid| candidates.iter().find(|c| c.desktop_id == cid))
            .map(|c| (Some(c.name.clone()), c.icon_path.clone()))
            .unwrap_or_else(|| {
                (
                    current_id
                        .as_deref()
                        .map(|cid| cid.trim_end_matches(".desktop").to_string()),
                    None,
                )
            });

        slots.push(DefaultAppSlot {
            category,
            current_desktop_id: current_id,
            current_name,
            current_icon,
            candidates,
        });
    }

    DefaultAppsSnapshot {
        slots,
        xdg_mime_available,
        mimeapps_path: mimeapps_path.to_path_buf(),
    }
}

/// Fallback writer for `~/.config/mimeapps.list` when `xdg-mime` is absent.
/// Preserves all other sections and unrelated MIME entries and writes atomically.
pub fn update_mimeapps_file(path: &Path, mimes: &[&str], desktop_id: &str) -> Result<()> {
    if veyra_core::config::managed_path(path) {
        bail!("Refusing to overwrite a linked or version controlled MIME configuration.");
    }
    let existing = match fs::read_to_string(path) {
        Ok(data) => data,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(e) => return Err(e.into()),
    };
    let mut section_order: Vec<String> = Vec::new();
    let mut sections: BTreeMap<String, Vec<(String, String)>> = BTreeMap::new();
    let mut current_section: Option<String> = None;

    for raw in existing.lines() {
        let trimmed = raw.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        if trimmed.starts_with('[') && trimmed.ends_with(']') {
            let sec = trimmed.to_string();
            if !section_order.contains(&sec) {
                section_order.push(sec.clone());
            }
            sections.entry(sec.clone()).or_default();
            current_section = Some(sec);
            continue;
        }
        if let Some(sec) = &current_section
            && let Some((k, v)) = trimmed.split_once('=')
        {
            sections
                .entry(sec.clone())
                .or_default()
                .push((k.trim().to_string(), v.trim().to_string()));
        }
    }

    let def_sec = "[Default Applications]".to_string();
    if !section_order.contains(&def_sec) {
        section_order.insert(0, def_sec.clone());
    }
    let rows = sections.entry(def_sec.clone()).or_default();
    for mime in mimes {
        if let Some(pair) = rows.iter_mut().find(|(k, _)| k.eq_ignore_ascii_case(mime)) {
            pair.1 = desktop_id.to_string();
        } else {
            rows.push(((*mime).to_string(), desktop_id.to_string()));
        }
    }

    let mut out = String::new();
    for (idx, sec) in section_order.iter().enumerate() {
        if idx > 0 {
            out.push('\n');
        }
        out.push_str(sec);
        out.push('\n');
        if let Some(pairs) = sections.get(sec) {
            for (k, v) in pairs {
                out.push_str(&format!("{k}={v}\n"));
            }
        }
    }

    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let tmp = tempfile::NamedTempFile::new_in(path.parent().context("Missing MIME directory")?)?;
    fs::write(tmp.path(), out)?;
    tmp.persist(path)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_desktop_entry_and_ignores_action_sections() {
        let sample = r#"
[Desktop Entry]
Type=Application
Name=Zen Browser
Icon=zen-browser
MimeType=text/html;x-scheme-handler/http;x-scheme-handler/https;application/pdf;
Categories=Network;WebBrowser;

[Desktop Action new-window]
Name=New Window
Exec=zen-browser --new-window
"#;
        let parsed = parse_desktop_entry("zen.desktop", "System", sample).expect("parsed");
        assert_eq!(parsed.name, "Zen Browser");
        assert_eq!(parsed.icon_spec.as_deref(), Some("zen-browser"));
        assert!(parsed.mime_types.contains("x-scheme-handler/https"));
        assert!(!parsed.no_display);
    }

    #[test]
    fn matches_candidates_and_includes_active_default_even_without_mime() {
        let mut entries = HashMap::new();
        entries.insert(
            "io.github.yappologistic.Maia.desktop".into(),
            parse_desktop_entry(
                "io.github.yappologistic.Maia.desktop",
                "User",
                "[Desktop Entry]\nType=Application\nName=Maia\nMimeType=inode/directory;\n",
            )
            .unwrap(),
        );
        entries.insert(
            "org.gnome.FileRoller.desktop".into(),
            parse_desktop_entry(
                "org.gnome.FileRoller.desktop",
                "System",
                "[Desktop Entry]\nType=Application\nName=Archive Manager\nMimeType=application/zip;\n",
            )
            .unwrap(),
        );

        let resolver = IconResolver::default();
        let snap = build_snapshot_from_entries(
            &entries,
            &resolver,
            true,
            Path::new("/tmp/mimeapps.list"),
            &HashMap::new(),
            |mime| match mime {
                "application/zip" => Some("io.github.yappologistic.Maia.desktop".into()),
                _ => None,
            },
        );

        let archive_slot = snap
            .slots
            .iter()
            .find(|s| s.category == DefaultAppCategory::ArchiveManager)
            .expect("archive slot");
        assert_eq!(
            archive_slot.current_desktop_id.as_deref(),
            Some("io.github.yappologistic.Maia.desktop")
        );
        assert_eq!(archive_slot.current_name.as_deref(), Some("Maia"));
        assert_eq!(archive_slot.candidates.len(), 2);
        assert_eq!(
            archive_slot.candidates[0].desktop_id,
            "io.github.yappologistic.Maia.desktop"
        );
    }

    #[test]
    fn linked_mimeapps_file_is_left_alone() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("mimeapps.list");
        let source = dir.path().join("original");
        fs::write(&source, "original").unwrap();
        std::os::unix::fs::symlink(&source, &file).unwrap();
        assert!(update_mimeapps_file(&file, &["image/png"], "app.desktop").is_err());
        assert!(file.is_symlink());
        assert_eq!(fs::read_to_string(&source).unwrap(), "original");
    }

    #[test]
    fn updates_mimeapps_list_safely_preserving_other_entries() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("mimeapps.list");
        fs::write(
            &file,
            "[Default Applications]\napplication/pdf=inkfall.desktop\ninode/directory=ski.desktop\n\n[Added Associations]\napplication/pdf=inkfall.desktop;zen.desktop;\n",
        )
        .unwrap();

        update_mimeapps_file(
            &file,
            DefaultAppCategory::PdfViewer.mimes(),
            "org.kde.okular.desktop",
        )
        .unwrap();

        let after = fs::read_to_string(&file).unwrap();
        assert!(after.contains("application/pdf=org.kde.okular.desktop"));
        assert!(after.contains("inode/directory=ski.desktop"));
        assert!(after.contains("[Added Associations]"));
        assert!(after.contains("application/pdf=inkfall.desktop;zen.desktop;"));
    }
}
