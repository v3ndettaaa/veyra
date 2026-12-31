use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};
use veyra_core::{config::ensure_unmanaged, run_capture};
use walkdir::WalkDir;

const GOOGLE_FONTS_META_URL: &str = "https://fonts.google.com/metadata/fonts";
const CATALOG_CACHE_TTL: Duration = Duration::from_secs(60 * 60 * 24);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum FontSource {
    User,
    System,
    Disabled,
}

impl FontSource {
    pub fn label(self) -> &'static str {
        match self {
            Self::User => "User",
            Self::System => "System",
            Self::Disabled => "Disabled",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FontFaceInfo {
    pub style: String,
    pub weight: u16,
    pub italic: bool,
    pub path: PathBuf,
    pub size_bytes: u64,
    pub format: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FontFamilyInfo {
    pub id: String,
    pub family: String,
    pub source: FontSource,
    pub is_monospace: bool,
    pub is_variable: bool,
    pub format: String,
    pub total_bytes: u64,
    pub faces: Vec<FontFaceInfo>,
    pub primary_dir: PathBuf,
}

#[derive(Debug, Clone, Default)]
pub struct FontInventory {
    pub families: Vec<FontFamilyInfo>,
    pub user_count: usize,
    pub mono_count: usize,
    pub variable_count: usize,
    pub disabled_count: usize,
    pub total_bytes: u64,
    /// Precomputed O(1) lookup tables for active (non-disabled) installed fonts.
    pub installed_exact: HashSet<String>,
    pub installed_compact: HashSet<String>,
    pub installed_nerd_compact: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum RemoteFontProvider {
    GoogleFonts,
    NerdFonts,
}

impl RemoteFontProvider {
    pub fn label(self) -> &'static str {
        match self {
            Self::GoogleFonts => "Google Fonts",
            Self::NerdFonts => "Nerd Fonts",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RemoteFontEntry {
    pub id: String,
    pub family: String,
    pub provider: RemoteFontProvider,
    pub category: String,
    pub designer: String,
    pub description: String,
    pub subsets: Vec<String>,
    pub weights: Vec<u16>,
    pub has_italic: bool,
    pub is_variable: bool,
    pub popularity: u32,
    /// For Nerd Fonts: release archive name (e.g. `JetBrainsMono` -> `JetBrainsMono.tar.xz`).
    pub archive_name: Option<String>,
    /// Fontconfig prefix/match hint used to detect whether a Nerd Font is already installed.
    pub match_hint: Option<String>,
}

impl RemoteFontEntry {
    pub fn supports_persian_arabic(&self) -> bool {
        self.subsets
            .iter()
            .any(|s| s.eq_ignore_ascii_case("arabic") || s.eq_ignore_ascii_case("persian"))
    }

    pub fn is_installed_in(&self, inventory: &FontInventory) -> bool {
        let needle = self.family.to_lowercase();
        if inventory.installed_exact.contains(&needle) {
            return true;
        }
        let compact = compact_key(&self.family);
        if inventory.installed_compact.contains(&compact) {
            return true;
        }
        if let Some(ref hint) = self.match_hint {
            let hc = compact_key(hint);
            return inventory
                .installed_nerd_compact
                .iter()
                .any(|fc| fc.contains(&hc));
        }
        false
    }
}

pub fn user_fonts_root() -> PathBuf {
    dirs::data_local_dir()
        .unwrap_or_else(|| PathBuf::from(".local/share"))
        .join("fonts")
}

pub fn veyra_fonts_dir() -> PathBuf {
    user_fonts_root().join("veyra")
}

pub fn disabled_fonts_root() -> PathBuf {
    dirs::data_local_dir()
        .unwrap_or_else(|| PathBuf::from(".local/share"))
        .join("veyra")
        .join("disabled-fonts")
}

pub fn font_preview_cache_dir() -> PathBuf {
    dirs::cache_dir()
        .unwrap_or_else(|| PathBuf::from(".cache"))
        .join("veyra")
        .join("font-previews")
}

fn google_catalog_cache_path() -> PathBuf {
    dirs::cache_dir()
        .unwrap_or_else(|| PathBuf::from(".cache"))
        .join("veyra")
        .join("google-fonts.json")
}

/// Scans all installed Fontconfig families plus any user fonts disabled via Veyra.
pub fn load_installed_fonts() -> FontInventory {
    let mut grouped: BTreeMap<String, Vec<FontFaceInfo>> = BTreeMap::new();
    let mut mono_flags: HashMap<String, bool> = HashMap::new();

    if let Ok(out) = run_capture(
        "fc-list",
        &[
            "--format",
            "%{family[0]}\t%{style[0]}\t%{file}\t%{spacing}\t%{fontformat}\t%{weight}\n",
        ],
    ) && out.success()
    {
        for line in out.stdout.lines() {
            let parts: Vec<&str> = line.split('\t').collect();
            if parts.len() < 3 {
                continue;
            }
            let raw_family = parts[0].trim();
            if raw_family.is_empty() || should_skip_family(raw_family) {
                continue;
            }
            let style_raw = parts[1].trim();
            let file_path = PathBuf::from(parts[2].trim());
            if !file_path.is_file() {
                continue;
            }
            let spacing: u32 = parts.get(3).and_then(|s| s.trim().parse().ok()).unwrap_or(0);
            let format = parts
                .get(4)
                .map(|s| normalize_format(s.trim(), &file_path))
                .unwrap_or_else(|| normalize_format("", &file_path));
            let fc_weight: u32 = parts
                .get(5)
                .and_then(|s| s.trim().parse().ok())
                .unwrap_or(80);

            let (family, inferred_style) = normalize_family_name(raw_family);
            if should_skip_family(&family) {
                continue;
            }

            let is_var_face = is_variable_face(&file_path);
            let style = if is_var_face {
                if style_raw.to_lowercase().contains("italic")
                    || file_path
                        .to_string_lossy()
                        .to_lowercase()
                        .contains("italic")
                {
                    "Variable Italic".to_string()
                } else {
                    "Variable".to_string()
                }
            } else if !style_raw.is_empty() {
                style_raw.to_string()
            } else if let Some(inf) = inferred_style {
                inf.to_string()
            } else {
                "Regular".to_string()
            };

            let weight = map_weight(&style, fc_weight);
            let italic = style.to_lowercase().contains("italic")
                || style.to_lowercase().contains("oblique");
            let size_bytes = fs::metadata(&file_path).map(|m| m.len()).unwrap_or(0);

            let is_mono = spacing >= 90 || looks_monospace(&family);
            mono_flags
                .entry(family.clone())
                .and_modify(|v| *v |= is_mono)
                .or_insert(is_mono);

            let faces = grouped.entry(family).or_default();
            if !faces.iter().any(|f| f.path == file_path) {
                faces.push(FontFaceInfo {
                    style,
                    weight,
                    italic,
                    path: file_path,
                    size_bytes,
                    format,
                });
            }
        }
    }

    let home_dir = dirs::home_dir().unwrap_or_default();
    let mut families = Vec::new();

    for (family, mut faces) in grouped {
        faces.sort_by(|a, b| {
            a.weight
                .cmp(&b.weight)
                .then_with(|| a.italic.cmp(&b.italic))
                .then_with(|| a.style.cmp(&b.style))
        });

        let total_bytes: u64 = faces.iter().map(|f| f.size_bytes).sum();
        let all_user = !faces.is_empty()
            && faces
                .iter()
                .all(|f| !home_dir.as_os_str().is_empty() && f.path.starts_with(&home_dir));
        let source = if all_user {
            FontSource::User
        } else {
            FontSource::System
        };
        let is_variable = faces.iter().any(|f| is_variable_face(&f.path));
        let format = faces
            .first()
            .map(|f| f.format.clone())
            .unwrap_or_else(|| "TrueType".to_string());
        let primary_dir = faces
            .first()
            .and_then(|f| f.path.parent())
            .map(|p| p.to_path_buf())
            .unwrap_or_else(user_fonts_root);

        families.push(FontFamilyInfo {
            id: format!("installed:{}", slugify(&family)),
            is_monospace: *mono_flags.get(&family).unwrap_or(&false),
            family,
            source,
            is_variable,
            format,
            total_bytes,
            faces,
            primary_dir,
        });
    }

    // Also include disabled user fonts stored in ~/.local/share/veyra/disabled-fonts/<slug>/
    let disabled_root = disabled_fonts_root();
    if let Ok(entries) = fs::read_dir(&disabled_root) {
        for entry in entries.flatten() {
            let dir = entry.path();
            if !dir.is_dir() {
                continue;
            }
            let display_name = fs::read_to_string(dir.join(".family"))
                .ok()
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| {
                    dir.file_name()
                        .and_then(|n| n.to_str())
                        .unwrap_or("Disabled Font")
                        .replace('-', " ")
                });

            let mut faces = Vec::new();
            for fentry in WalkDir::new(&dir).max_depth(3).into_iter().flatten() {
                let p = fentry.path();
                if p.is_file() && is_font_file(p) {
                    let size_bytes = fs::metadata(p).map(|m| m.len()).unwrap_or(0);
                    let style = p
                        .file_stem()
                        .and_then(|s| s.to_str())
                        .unwrap_or("Regular")
                        .to_string();
                    let format = normalize_format("", p);
                    faces.push(FontFaceInfo {
                        weight: map_weight(&style, 80),
                        italic: style.to_lowercase().contains("italic"),
                        style,
                        path: p.to_path_buf(),
                        size_bytes,
                        format,
                    });
                }
            }
            if faces.is_empty() {
                continue;
            }
            let total_bytes: u64 = faces.iter().map(|f| f.size_bytes).sum();
            let format = faces[0].format.clone();
            families.push(FontFamilyInfo {
                id: format!("disabled:{}", slugify(&display_name)),
                is_monospace: looks_monospace(&display_name),
                family: display_name,
                source: FontSource::Disabled,
                is_variable: false,
                format,
                total_bytes,
                faces,
                primary_dir: dir,
            });
        }
    }

    families.sort_by(|a, b| {
        a.family
            .to_lowercase()
            .cmp(&b.family.to_lowercase())
    });

    let user_count = families
        .iter()
        .filter(|f| f.source == FontSource::User)
        .count();
    let mono_count = families.iter().filter(|f| f.is_monospace).count();
    let variable_count = families.iter().filter(|f| f.is_variable).count();
    let disabled_count = families
        .iter()
        .filter(|f| f.source == FontSource::Disabled)
        .count();
    let mut seen_paths = std::collections::HashSet::new();
    let total_bytes: u64 = families
        .iter()
        .flat_map(|f| f.faces.iter())
        .filter(|face| seen_paths.insert(face.path.clone()))
        .map(|face| face.size_bytes)
        .sum();

    let mut installed_exact = HashSet::with_capacity(families.len());
    let mut installed_compact = HashSet::with_capacity(families.len());
    let mut installed_nerd_compact = Vec::new();
    for f in &families {
        if f.source == FontSource::Disabled {
            continue;
        }
        let fl = f.family.to_lowercase();
        let fc = compact_key(&f.family);
        if fl.contains("nerd") {
            installed_nerd_compact.push(fc.clone());
        }
        installed_exact.insert(fl);
        installed_compact.insert(fc);
    }

    FontInventory {
        families,
        user_count,
        mono_count,
        variable_count,
        disabled_count,
        total_bytes,
        installed_exact,
        installed_compact,
        installed_nerd_compact,
    }
}

/// Refreshes Fontconfig cache cleanly in the user environment.
pub fn refresh_font_cache() {
    let _ = run_capture("fc-cache", &["-f"]);
}

fn check_font_family(family: &FontFamilyInfo) -> Result<()> {
    ensure_unmanaged(&family.primary_dir)?;
    let roots = [
        user_fonts_root(),
        disabled_fonts_root(),
        dirs::home_dir()
            .context("could not resolve home directory")?
            .join(".fonts"),
    ];
    for face in &family.faces {
        if !roots.iter().any(|root| face.path.starts_with(root)) {
            bail!(
                "Font is outside the user font directories: {}",
                face.path.display()
            );
        }
        ensure_unmanaged(&face.path)?;
    }
    Ok(())
}

fn prune_disabled_family(dir: &Path) {
    if dir.parent().is_some_and(|p| p == disabled_fonts_root()) {
        let marker = dir.join(".family");
        if ensure_unmanaged(&marker).is_ok() {
            let _ = fs::remove_file(marker);
        }
        let _ = fs::remove_dir(dir);
    }
}

/// Moves a user font between active `~/.local/share/fonts/veyra/Active/<slug>` and
/// `~/.local/share/veyra/disabled-fonts/<slug>` so it can be toggled without losing files.
pub fn set_user_font_enabled(family: &FontFamilyInfo, enable: bool) -> Result<()> {
    if enable && family.source != FontSource::Disabled {
        return Ok(());
    }
    if !enable && family.source != FontSource::User {
        bail!("Only user-installed fonts can be disabled");
    }
    check_font_family(family)?;
    let slug = slugify(&family.family);
    let target_dir = if enable {
        veyra_fonts_dir().join("Active").join(&slug)
    } else {
        disabled_fonts_root().join(&slug)
    };
    // Check every face before moving the first one.
    ensure_unmanaged(&target_dir)?;
    let mut moves = Vec::new();
    for face in &family.faces {
        let name = face.path.file_name().context("Invalid font filename")?;
        let dest = target_dir.join(name);
        ensure_unmanaged(&dest)?;
        moves.push((&face.path, dest));
    }
    fs::create_dir_all(&target_dir)?;
    if !enable {
        let marker = target_dir.join(".family");
        ensure_unmanaged(&marker)?;
        fs::write(marker, &family.family)?;
    }
    for (src, dest) in moves {
        move_file_safe(src, &dest)?;
    }
    if enable {
        prune_disabled_family(&family.primary_dir);
    } else {
        prune_empty_dir(&family.primary_dir, &user_fonts_root());
    }

    refresh_font_cache();
    Ok(())
}

/// Safely removes all files of a user-installed or disabled font family.
pub fn remove_user_font(family: &FontFamilyInfo) -> Result<()> {
    if family.source == FontSource::System {
        bail!("System fonts in /usr/share/fonts are managed by your package manager");
    }
    check_font_family(family)?;
    for face in &family.faces {
        if face.path.exists() {
            fs::remove_file(&face.path)
                .with_context(|| format!("removing {}", face.path.display()))?;
        }
    }

    if family.source == FontSource::Disabled
        && family.primary_dir.starts_with(disabled_fonts_root())
    {
        prune_disabled_family(&family.primary_dir);
    } else {
        prune_empty_dir(&family.primary_dir, &user_fonts_root());
    }

    refresh_font_cache();
    Ok(())
}

/// Imports local `.ttf`/`.otf`/`.ttc`/`.woff2` files or `.zip`/`.tar.*` archives into
/// `~/.local/share/fonts/veyra/Imported/` and returns all installed font file paths.
pub fn install_local_font_paths(paths: &[PathBuf]) -> Result<Vec<PathBuf>> {
    let dest_root = veyra_fonts_dir().join("Imported");
    ensure_unmanaged(&dest_root)?;
    fs::create_dir_all(&dest_root)?;
    let mut installed = Vec::new();

    for path in paths {
        if !path.is_file() {
            continue;
        }
        let lower = path.to_string_lossy().to_lowercase();
        if is_font_file(path) {
            if let Some(fname) = path.file_name() {
                let dest = dest_root.join(fname);
                ensure_unmanaged(&dest)?;
                fs::copy(path, &dest).with_context(|| format!("copying {}", path.display()))?;
                installed.push(dest);
            }
        } else if lower.ends_with(".zip")
            || lower.ends_with(".tar.xz")
            || lower.ends_with(".tar.gz")
            || lower.ends_with(".tgz")
        {
            let stem = path
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("font-pack");
            let sub = dest_root.join(slugify(stem));
            installed.extend(extract_font_archive(path, &sub)?);
        }
    }

    if installed.is_empty() {
        bail!("No supported font files (.ttf, .otf, .ttc, .woff2) were found");
    }

    refresh_font_cache();
    Ok(installed)
}

/// Opens the native Linux file chooser (`zenity` / `kdialog`) to select local fonts or archives.
pub fn pick_local_font_files() -> Vec<PathBuf> {
    if let Ok(out) = run_capture(
        "zenity",
        &[
            "--file-selection",
            "--multiple",
            "--separator=\n",
            "--title=Import Font Files or Archives",
            "--file-filter=Fonts & Archives (*.ttf *.otf *.ttc *.woff2 *.zip *.tar.xz) | *.ttf *.otf *.ttc *.woff2 *.TTF *.OTF *.zip *.tar.xz *.tar.gz",
        ],
    ) && out.success()
    {
        return out
            .stdout
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty())
            .map(PathBuf::from)
            .collect();
    }

    if let Ok(out) = run_capture(
        "kdialog",
        &[
            "--getopenfilename",
            "--multiple",
            "--separate-output",
            ".",
            "*.ttf *.otf *.ttc *.woff2 *.zip *.tar.xz | Fonts & Archives",
        ],
    ) && out.success()
    {
        return out
            .stdout
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty())
            .map(PathBuf::from)
            .collect();
    }

    Vec::new()
}

/// Reads the current GTK/GNOME desktop UI or monospace font via `gsettings` (read-only).
pub fn read_current_gtk_font(mono: bool) -> Option<String> {
    let key = if mono {
        "monospace-font-name"
    } else {
        "font-name"
    };
    let out = run_capture("gsettings", &["get", "org.gnome.desktop.interface", key]).ok()?;
    if !out.success() {
        return None;
    }
    let cleaned = out.stdout.trim().trim_matches('\'').trim_matches('"').trim();
    if cleaned.is_empty() {
        None
    } else {
        Some(cleaned.to_string())
    }
}

/// Applies a font family as the system GTK/GNOME desktop UI or monospace font via `gsettings`.
pub fn apply_system_gtk_font(family: &str, mono: bool, size: u32) -> Result<String> {
    let key = if mono {
        "monospace-font-name"
    } else {
        "font-name"
    };
    let value = format!("{family} {size}");
    let out = run_capture(
        "gsettings",
        &["set", "org.gnome.desktop.interface", key, &value],
    )?;
    if !out.success() {
        bail!(
            "gsettings failed: {}",
            out.stderr.trim()
        );
    }
    Ok(format!("System GTK {} set to {value}", if mono { "mono font" } else { "UI font" }))
}

// ---------- Online Catalogs: Google Fonts & Nerd Fonts ----------

#[derive(Deserialize)]
struct GoogleMetadataResponse {
    #[serde(rename = "familyMetadataList")]
    family_metadata_list: Vec<GoogleFamilyRaw>,
}

#[derive(Deserialize)]
struct GoogleFamilyRaw {
    family: String,
    #[serde(default)]
    category: String,
    #[serde(default)]
    subsets: Vec<String>,
    #[serde(default)]
    fonts: HashMap<String, serde_json::Value>,
    #[serde(default)]
    axes: Vec<serde_json::Value>,
    #[serde(default)]
    designers: Vec<String>,
    #[serde(default)]
    popularity: u32,
}

/// Fetches the complete Google Fonts catalog (~1,900+ families) with 24-hour local disk caching.
pub fn fetch_google_fonts_catalog(force_refresh: bool) -> Result<Vec<RemoteFontEntry>> {
    let cache_path = google_catalog_cache_path();

    let raw_json = if !force_refresh && is_fresh_cache(&cache_path, CATALOG_CACHE_TTL) {
        fs::read_to_string(&cache_path)?
    } else {
        let agent = http_agent();
        let mut resp = agent
            .get(GOOGLE_FONTS_META_URL)
            .header("User-Agent", "Veyra/1.0")
            .call()
            .context("fetching Google Fonts catalog")?;
        let text = resp
            .body_mut()
            .with_config()
            .limit(12 * 1024 * 1024)
            .read_to_string()
            .context("reading Google Fonts JSON")?;
        if let Some(parent) = cache_path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        let _ = fs::write(&cache_path, &text);
        text
    };

    parse_google_catalog_json(&raw_json)
}

pub fn parse_google_catalog_json(raw_json: &str) -> Result<Vec<RemoteFontEntry>> {
    // Google Fonts metadata occasionally prefixes with `)]}'\n`
    let cleaned = raw_json
        .trim_start()
        .strip_prefix(")]}'")
        .unwrap_or(raw_json)
        .trim_start();
    let parsed: GoogleMetadataResponse =
        serde_json::from_str(cleaned).context("parsing Google Fonts catalog")?;

    let mut entries = Vec::with_capacity(parsed.family_metadata_list.len());
    for item in parsed.family_metadata_list {
        let mut weights = Vec::new();
        let mut has_italic = false;
        for key in item.fonts.keys() {
            if let Some(num) = key.strip_suffix('i') {
                has_italic = true;
                if let Ok(w) = num.parse::<u16>()
                    && !weights.contains(&w)
                {
                    weights.push(w);
                }
            } else if let Ok(w) = key.parse::<u16>()
                && !weights.contains(&w)
            {
                weights.push(w);
            }
        }
        if weights.is_empty() {
            weights.push(400);
        }
        weights.sort_unstable();

        let subsets: Vec<String> = item
            .subsets
            .into_iter()
            .filter(|s| s != "menu")
            .collect();
        let designer = item
            .designers
            .first()
            .cloned()
            .unwrap_or_else(|| "Google Fonts".to_string());
        let is_variable = !item.axes.is_empty();
        let description = format!(
            "{} · {} weight{}{}",
            if item.category.is_empty() {
                "Sans Serif"
            } else {
                &item.category
            },
            weights.len(),
            if weights.len() == 1 { "" } else { "s" },
            if is_variable { " · Variable" } else { "" }
        );

        entries.push(RemoteFontEntry {
            id: format!("google:{}", slugify(&item.family)),
            family: item.family,
            provider: RemoteFontProvider::GoogleFonts,
            category: item.category,
            designer,
            description,
            subsets,
            weights,
            has_italic,
            is_variable,
            popularity: if item.popularity == 0 {
                9999
            } else {
                item.popularity
            },
            archive_name: None,
            match_hint: None,
        });
    }

    entries.sort_by(|a, b| {
        a.popularity
            .cmp(&b.popularity)
            .then_with(|| a.family.cmp(&b.family))
    });
    Ok(entries)
}

/// Fetches a single Regular-weight `.ttf` preview for a Google Font into `~/.cache/veyra/font-previews/`
/// so GPUI can render a real live typographic specimen BEFORE the user installs it!
pub fn fetch_google_font_preview(entry: &RemoteFontEntry) -> Result<PathBuf> {
    let cache_dir = font_preview_cache_dir();
    fs::create_dir_all(&cache_dir)?;
    let slug = slugify(&entry.family);
    let cached = cache_dir.join(format!("{slug}.ttf"));
    if cached.is_file() && fs::metadata(&cached).is_ok_and(|m| m.len() > 1024) {
        return Ok(cached);
    }

    let preview_weight = if entry.weights.contains(&400) {
        400
    } else {
        entry.weights.first().copied().unwrap_or(400)
    };

    let encoded = url_encode_family(&entry.family);
    let css_url = format!("https://fonts.googleapis.com/css2?family={encoded}:wght@{preview_weight}");
    let agent = http_agent();
    let css = agent
        .get(&css_url)
        .header("User-Agent", "Mozilla/5.0")
        .call()
        .context("requesting Google Fonts CSS2 preview")?
        .body_mut()
        .read_to_string()?;

    let urls = parse_css2_font_urls(&css);
    let (_, ttf_url) = urls
        .first()
        .context("no TrueType preview URL returned by Google Fonts")?;

    let bytes = agent
        .get(ttf_url)
        .header("User-Agent", "Mozilla/5.0")
        .call()?
        .body_mut()
        .with_config()
        .limit(12 * 1024 * 1024)
        .read_to_vec()?;

    let tmp = cache_dir.join(format!("{slug}.ttf.part"));
    fs::write(&tmp, &bytes)?;
    fs::rename(&tmp, &cached)?;
    Ok(cached)
}

/// Downloads all weights of a Google Font family as `.ttf` files into
/// `~/.local/share/fonts/veyra/GoogleFonts/<slug>/` and refreshes `fc-cache`.
pub fn install_google_font(
    entry: &RemoteFontEntry,
    mut on_progress: impl FnMut(String),
) -> Result<Vec<PathBuf>> {
    let slug = slugify(&entry.family);
    let dest_dir = veyra_fonts_dir().join("GoogleFonts").join(&slug);
    ensure_unmanaged(&dest_dir)?;
    fs::create_dir_all(&dest_dir)?;

    let encoded = url_encode_family(&entry.family);
    let weights_list: Vec<u16> = if entry.weights.is_empty() {
        vec![400]
    } else {
        entry.weights.clone()
    };

    let css_url = if entry.has_italic {
        let mut tuples = Vec::new();
        for &w in &weights_list {
            tuples.push(format!("0,{w}"));
        }
        for &w in &weights_list {
            tuples.push(format!("1,{w}"));
        }
        format!(
            "https://fonts.googleapis.com/css2?family={encoded}:ital,wght@{}",
            tuples.join(";")
        )
    } else {
        let w_str = weights_list
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
            .join(";");
        format!("https://fonts.googleapis.com/css2?family={encoded}:wght@{w_str}")
    };

    on_progress(format!("Fetching stylesheet for {}…", entry.family));
    let agent = http_agent();
    let css = match agent
        .get(&css_url)
        .header("User-Agent", "Mozilla/5.0")
        .call()
    {
        Ok(mut r) => r.body_mut().read_to_string()?,
        Err(_) => {
            // Fallback to simple weights query without italic axis if a family only offers subset italics
            let w_str = weights_list
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>()
                .join(";");
            let fallback_url =
                format!("https://fonts.googleapis.com/css2?family={encoded}:wght@{w_str}");
            agent
                .get(&fallback_url)
                .header("User-Agent", "Mozilla/5.0")
                .call()
                .context("fetching Google Fonts stylesheet")?
                .body_mut()
                .read_to_string()?
        }
    };

    let urls = parse_css2_font_urls(&css);
    if urls.is_empty() {
        bail!("Could not resolve downloadable font faces for {}", entry.family);
    }

    let total = urls.len();
    let mut installed = Vec::new();
    for (idx, (variant_label, url)) in urls.into_iter().enumerate() {
        on_progress(format!(
            "Downloading {} ({}/{}) · {variant_label}",
            entry.family,
            idx + 1,
            total
        ));
        let bytes = agent
            .get(&url)
            .header("User-Agent", "Mozilla/5.0")
            .call()
            .with_context(|| format!("downloading {url}"))?
            .body_mut()
            .with_config()
            .limit(16 * 1024 * 1024)
            .read_to_vec()?;

        let fname = format!("{slug}-{variant_label}.ttf");
        let dest = dest_dir.join(fname);
        ensure_unmanaged(&dest)?;
        fs::write(&dest, &bytes)?;
        installed.push(dest);
    }

    on_progress("Refreshing Fontconfig cache (fc-cache -f)…".into());
    refresh_font_cache();
    on_progress(format!(
        "Installed {} ({} face(s)) → {}",
        entry.family,
        installed.len(),
        dest_dir.display()
    ));
    Ok(installed)
}

/// Curated catalog of top developer Nerd Fonts downloaded directly from official
/// `ryanoasis/nerd-fonts` GitHub Releases.
pub fn nerd_fonts_catalog() -> Vec<RemoteFontEntry> {
    const SPECS: &[(&str, &str, &str, &str)] = &[
        ("JetBrainsMono Nerd Font", "JetBrainsMono", "JetBrains", "Crisp developer mono with rich ligatures and Nerd icons"),
        ("FiraCode Nerd Font", "FiraCode", "Nikita Prokopov", "Classic programming font with expressive code ligatures"),
        ("CaskaydiaCove Nerd Font", "CascadiaCode", "Microsoft", "Modern terminal typeface crafted for Windows Terminal & editors"),
        ("GeistMono Nerd Font", "GeistMono", "Vercel", "Sharp geometric Swiss-inspired monospace with Nerd glyphs"),
        ("Iosevka Nerd Font", "Iosevka", "Belleve Invis", "Slender, space-efficient monospace built for dense code"),
        ("Monaspace Nerd Font", "Monaspace", "GitHub Next", "GitHub's five-style texture-healing monospace superfamily"),
        ("CommitMono Nerd Font", "CommitMono", "Eigils", "Neutral, anonymous programming font tuned for calm legibility"),
        ("Hack Nerd Font", "Hack", "Chris Simpkins", "Workhorse open-source terminal font with bold punctuation"),
        ("MesloLG Nerd Font", "Meslo", "André Berg", "Customized Menlo variant prized by Powerlevel10k users"),
        ("IntelOneMono Nerd Font", "IntelOneMono", "Intel", "Expressive, low-vision-friendly developer monospace"),
        ("BlexMono Nerd Font", "IBMPlexMono", "IBM", "Precision engineered monospace from the IBM Plex family"),
        ("ZedMono Nerd Font", "ZedMono", "Zed Industries", "Compact Iosevka-derived mono crafted for the Zed editor"),
        ("0xProto Nerd Font", "0xProto", "0xType", "High-legibility contemporary coding font with clear glyphs"),
        ("VictorMono Nerd Font", "VictorMono", "Rune B", "Crisp mono paired with cursive italic comments"),
        ("MartianMono Nerd Font", "MartianMono", "Evil Martians", "Brutalist, high-x-height monospace built for interfaces"),
        ("Recursive Nerd Font", "Recursive", "Arrow Type", "Expressive variable mono bridging casual and linear styles"),
        ("RobotoMono Nerd Font", "RobotoMono", "Christian Robertson", "Clean, familiar monospace sibling of Roboto"),
        ("SauceCodePro Nerd Font", "SourceCodePro", "Adobe", "Balanced, classic Adobe coding font with Nerd glyphs"),
        ("UbuntuMono Nerd Font", "UbuntuMono", "Dalton Maag", "Warm, compact terminal typeface with humanist curves"),
        ("SpaceMono Nerd Font", "SpaceMono", "Colophon Foundry", "Editorial geometric monospace with retro-tech character"),
        ("Lilex Nerd Font", "Lilex", "Mikhail Ilyin", "Modern programming font based on IBM Plex with ligatures"),
        ("Inconsolata Nerd Font", "Inconsolata", "Raph Levien", "Humanist monospace designed for crisp code listings"),
        ("FiraMono Nerd Font", "FiraMono", "Mozilla", "Clean Mozilla monospace without ligature substitutions"),
        ("DejaVuSansMono Nerd Font", "DejaVuSansMono", "DejaVu", "Broad Unicode coverage classic Linux terminal font"),
        ("FantasqueSansMono Nerd Font", "FantasqueSansMono", "Jany Belluz", "Playful yet super-readable handwritten-touch code font"),
        ("Agave Nerd Font", "Agave", "Agarick", "Compact, geometric fixed-width typeface with crisp verticals"),
        ("Hurmit Nerd Font", "Hermit", "Pablo Caro", "Clean, well-spaced coding font built for long sessions"),
        ("Symbols Nerd Font", "NerdFontsSymbolsOnly", "Nerd Fonts", "Fallback symbol-only icon font for pairing with any mono font"),
    ];

    SPECS
        .iter()
        .enumerate()
        .map(|(idx, &(family, archive, designer, desc))| RemoteFontEntry {
            id: format!("nerd:{}", slugify(archive)),
            family: family.to_string(),
            provider: RemoteFontProvider::NerdFonts,
            category: "Monospace".to_string(),
            designer: designer.to_string(),
            description: desc.to_string(),
            subsets: vec!["latin".into(), "nerd-icons".into()],
            weights: vec![300, 400, 500, 600, 700],
            has_italic: true,
            is_variable: false,
            popularity: (idx + 1) as u32,
            archive_name: Some(archive.to_string()),
            match_hint: Some(archive.to_string()),
        })
        .collect()
}

/// Downloads a Nerd Font `.tar.xz` from official GitHub Releases and extracts font files into
/// `~/.local/share/fonts/veyra/NerdFonts/<Archive>/`.
pub fn install_nerd_font(
    entry: &RemoteFontEntry,
    mut on_progress: impl FnMut(String),
) -> Result<Vec<PathBuf>> {
    let archive = entry
        .archive_name
        .as_deref()
        .context("missing Nerd Font archive name")?;
    let url = format!(
        "https://github.com/ryanoasis/nerd-fonts/releases/latest/download/{archive}.tar.xz"
    );

    on_progress(format!("Connecting to GitHub Releases for {archive}.tar.xz…"));
    let agent = http_agent();
    let mut resp = agent
        .get(&url)
        .header("User-Agent", "Veyra/1.0")
        .call()
        .with_context(|| format!("downloading {url}"))?;

    let content_len: Option<u64> = resp
        .headers()
        .get("content-length")
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.parse().ok());

    let tmp_dir = tempfile::tempdir().context("creating temporary download directory")?;
    let archive_path = tmp_dir.path().join(format!("{archive}.tar.xz"));
    let mut file = fs::File::create(&archive_path)?;

    let mut reader = resp.body_mut().as_reader();
    let mut buf = [0u8; 32 * 1024];
    let mut downloaded = 0u64;
    let mut last_report = 0u64;

    loop {
        let n = reader.read(&mut buf)?;
        if n == 0 {
            break;
        }
        file.write_all(&buf[..n])?;
        downloaded += n as u64;
        if downloaded.saturating_sub(last_report) >= 512 * 1024 {
            last_report = downloaded;
            if let Some(total) = content_len {
                let pct = (downloaded as f64 / total.max(1) as f64 * 100.0).min(100.0);
                on_progress(format!(
                    "Downloading {archive}.tar.xz · {:.0}% ({} / {})",
                    pct,
                    veyra_core::format_bytes(downloaded),
                    veyra_core::format_bytes(total)
                ));
            } else {
                on_progress(format!(
                    "Downloading {archive}.tar.xz · {}",
                    veyra_core::format_bytes(downloaded)
                ));
            }
        }
    }
    drop(file);

    on_progress(format!("Extracting {archive} font files…"));
    let dest_dir = veyra_fonts_dir().join("NerdFonts").join(archive);
    let installed = extract_font_archive(&archive_path, &dest_dir)?;

    on_progress("Refreshing Fontconfig cache (fc-cache -f)…".into());
    refresh_font_cache();
    on_progress(format!(
        "Installed {} ({} face(s)) → {}",
        entry.family,
        installed.len(),
        dest_dir.display()
    ));
    Ok(installed)
}

// ---------- Helpers ----------

fn http_agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(90)))
        .build()
        .into()
}

fn is_fresh_cache(path: &Path, ttl: Duration) -> bool {
    let Ok(meta) = fs::metadata(path) else {
        return false;
    };
    let Ok(modified) = meta.modified() else {
        return false;
    };
    SystemTime::now()
        .duration_since(modified)
        .is_ok_and(|age| age < ttl)
}

fn is_variable_face(path: &Path) -> bool {
    let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
    let lower = name.to_lowercase();
    name.contains('[') || lower.contains("variable") || lower.contains("-vf.")
}

fn is_font_file(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| {
            matches!(
                e.to_ascii_lowercase().as_str(),
                "ttf" | "otf" | "ttc" | "woff2"
            )
        })
}

fn extract_font_archive(archive: &Path, dest_dir: &Path) -> Result<Vec<PathBuf>> {
    let staging = tempfile::tempdir()?;
    let staging_str = staging.path().to_string_lossy().to_string();
    let arch_str = archive.to_string_lossy().to_string();
    let lower = arch_str.to_lowercase();

    let status = if lower.ends_with(".zip") {
        run_capture("unzip", &["-oq", &arch_str, "-d", &staging_str])?
    } else if lower.ends_with(".tar.xz") {
        run_capture("tar", &["-xJf", &arch_str, "-C", &staging_str])?
    } else {
        run_capture("tar", &["-xzf", &arch_str, "-C", &staging_str])?
    };

    if !status.success() {
        bail!("Archive extraction failed: {}", status.stderr.trim());
    }

    ensure_unmanaged(dest_dir)?;
    fs::create_dir_all(dest_dir)?;
    let mut installed = Vec::new();

    for entry in WalkDir::new(staging.path()).into_iter().flatten() {
        let p = entry.path();
        if !entry.file_type().is_file() || !is_font_file(p) {
            continue;
        }
        // Skip macOS metadata artifacts and Windows-only duplicate builds
        let fname = p.file_name().and_then(|n| n.to_str()).unwrap_or("");
        if fname.starts_with("._") || fname.contains("Windows Compatible") {
            continue;
        }
        let target = dest_dir.join(fname);
        ensure_unmanaged(&target)?;
        fs::copy(p, &target)?;
        installed.push(target);
    }

    if installed.is_empty() {
        bail!("Archive contained no installable .ttf/.otf font files");
    }
    Ok(installed)
}

fn move_file_safe(src: &Path, dest: &Path) -> Result<()> {
    ensure_unmanaged(dest)?;
    if fs::rename(src, dest).is_err() {
        fs::copy(src, dest)?;
        let _ = fs::remove_file(src);
    }
    Ok(())
}

fn prune_empty_dir(dir: &Path, stop_at: &Path) {
    let mut cur = dir.to_path_buf();
    while cur != stop_at && cur.starts_with(stop_at) {
        if fs::read_dir(&cur).is_ok_and(|mut it| it.next().is_none()) {
            let _ = fs::remove_dir(&cur);
            if let Some(parent) = cur.parent() {
                cur = parent.to_path_buf();
            } else {
                break;
            }
        } else {
            break;
        }
    }
}

fn url_encode_family(name: &str) -> String {
    let mut out = String::with_capacity(name.len() + 8);
    for b in name.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' => out.push(b as char),
            b' ' => out.push('+'),
            other => out.push_str(&format!("%{other:02X}")),
        }
    }
    out
}

/// Parses `@font-face` blocks from a Google Fonts CSS2 response into `(variant_label, ttf_url)` pairs.
pub fn parse_css2_font_urls(css: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let mut seen_urls = std::collections::HashSet::new();

    for block in css.split("@font-face") {
        let Some(body) = block.split('{').nth(1).and_then(|s| s.split('}').next()) else {
            continue;
        };
        let mut style = "normal".to_string();
        let mut weight = "400".to_string();
        let mut url = None;

        for line in body.lines() {
            let t = line.trim().trim_end_matches(';');
            if let Some(v) = t.strip_prefix("font-style:") {
                style = v.trim().to_string();
            } else if let Some(v) = t.strip_prefix("font-weight:") {
                weight = v.trim().replace(' ', "-");
            } else if let Some(rest) = t.split("url(").nth(1)
                && let Some(raw_url) = rest.split(')').next()
            {
                let cleaned = raw_url.trim().trim_matches('"').trim_matches('\'');
                if cleaned.starts_with("http") {
                    url = Some(cleaned.to_string());
                }
            }
        }

        if let Some(u) = url
            && seen_urls.insert(u.clone())
        {
            let label = if style == "italic" {
                format!("{weight}-italic")
            } else {
                weight
            };
            out.push((label, u));
        }
    }
    out
}

fn normalize_family_name(raw: &str) -> (String, Option<&'static str>) {
    const STYLE_SUFFIXES: &[(&str, &str)] = &[
        (" ExtraLight", "ExtraLight"),
        (" UltraLight", "UltraLight"),
        (" SemiBold", "SemiBold"),
        (" DemiBold", "DemiBold"),
        (" ExtraBold", "ExtraBold"),
        (" UltraBold", "UltraBold"),
        (" Thin", "Thin"),
        (" Light", "Light"),
        (" Regular", "Regular"),
        (" Medium", "Medium"),
        (" Bold", "Bold"),
        (" Black", "Black"),
        (" Heavy", "Heavy"),
        (" Italic", "Italic"),
    ];
    for &(suffix, style) in STYLE_SUFFIXES {
        if let Some(base) = raw.strip_suffix(suffix)
            && !base.trim().is_empty()
        {
            return (base.trim().to_string(), Some(style));
        }
    }
    (raw.to_string(), None)
}

fn should_skip_family(name: &str) -> bool {
    let lower = name.to_lowercase();
    const SKIP: &[&str] = &[
        "symbol",
        "emoji",
        "dingbat",
        "signwriting",
        "d050000l",
        "standard symbols",
        "webdings",
        "wingdings",
        "material symbols",
        "material icons",
        "font awesome",
    ];
    SKIP.iter().any(|s| lower.contains(s))
}

fn looks_monospace(name: &str) -> bool {
    let lower = name.to_lowercase();
    lower.contains("mono")
        || lower.contains("code")
        || lower.contains("nerd")
        || lower.contains("hack")
        || lower.contains("iosevka")
        || lower.contains("consola")
        || lower.contains("meslo")
        || lower.contains("courier")
        || lower.contains("0xproto")
        || lower.contains("agave")
        || lower.contains("hermit")
        || lower.contains("hurmit")
        || lower.contains("lilex")
}

fn normalize_format(fc_fmt: &str, path: &Path) -> String {
    match fc_fmt.to_lowercase().as_str() {
        "truetype" => "TrueType".into(),
        "cff" | "opentype" => "OpenType".into(),
        "type 1" => "Type 1".into(),
        _ => match path
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_ascii_lowercase()
            .as_str()
        {
            "otf" => "OpenType".into(),
            "woff2" => "WOFF2".into(),
            "ttc" => "Collection".into(),
            _ => "TrueType".into(),
        },
    }
}

fn map_weight(style: &str, fc_weight: u32) -> u16 {
    let s = style.to_lowercase();
    if s.contains("thin") || s.contains("hairline") {
        100
    } else if s.contains("extralight") || s.contains("ultralight") {
        200
    } else if s.contains("light") {
        300
    } else if s.contains("medium") {
        500
    } else if s.contains("semibold") || s.contains("demibold") {
        600
    } else if s.contains("extrabold") || s.contains("ultrabold") {
        800
    } else if s.contains("black") || s.contains("heavy") {
        900
    } else if s.contains("bold") {
        700
    } else if fc_weight >= 205 {
        800
    } else if fc_weight >= 180 {
        700
    } else if fc_weight >= 140 {
        600
    } else if fc_weight >= 100 {
        500
    } else if fc_weight <= 45 {
        200
    } else if fc_weight <= 60 {
        300
    } else {
        400
    }
}

fn compact_key(s: &str) -> String {
    s.chars()
        .filter(|c| c.is_alphanumeric())
        .map(|c| c.to_ascii_lowercase())
        .collect()
}

fn slugify(s: &str) -> String {
    let mut out = String::new();
    let mut dash = false;
    for c in s.chars() {
        if c.is_ascii_alphanumeric() {
            out.push(c.to_ascii_lowercase());
            dash = false;
        } else if !dash && !out.is_empty() {
            out.push('-');
            dash = true;
        }
    }
    out.trim_matches('-').to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn refuses_to_replace_a_linked_font() {
        let tmp = tempfile::tempdir().unwrap();
        let source = tmp.path().join("source.ttf");
        let dest = tmp.path().join("font.ttf");
        let original = tmp.path().join("original.ttf");
        fs::write(&source, b"new").unwrap();
        fs::write(&original, b"old").unwrap();
        std::os::unix::fs::symlink(&original, &dest).unwrap();
        assert!(move_file_safe(&source, &dest).is_err());
        assert_eq!(fs::read(source).unwrap(), b"new");
        assert_eq!(fs::read(original).unwrap(), b"old");
        assert!(dest.is_symlink());
    }

    #[test]
    fn parses_google_css2_face_urls() {
        let css = r#"
@font-face {
  font-family: 'Vazirmatn';
  font-style: normal;
  font-weight: 400;
  src: url(https://fonts.gstatic.com/s/vazirmatn/v16/regular.ttf) format('truetype');
}
@font-face {
  font-family: 'Vazirmatn';
  font-style: italic;
  font-weight: 700;
  src: url(https://fonts.gstatic.com/s/vazirmatn/v16/bold-it.ttf) format('truetype');
}
"#;
        let faces = parse_css2_font_urls(css);
        assert_eq!(faces.len(), 2);
        assert_eq!(faces[0].0, "400");
        assert!(faces[0].1.ends_with("regular.ttf"));
        assert_eq!(faces[1].0, "700-italic");
    }

    #[test]
    fn parses_google_metadata_catalog() {
        let sample = r#")]}'
{
  "familyMetadataList": [
    {
      "family": "Vazirmatn",
      "category": "Sans Serif",
      "subsets": ["menu", "arabic", "latin"],
      "fonts": {"400": {}, "700": {}, "400i": {}},
      "axes": [{"tag": "wght"}],
      "designers": ["Saber Rastikerdar"],
      "popularity": 42
    }
  ]
}"#;
        let list = parse_google_catalog_json(sample).unwrap();
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].family, "Vazirmatn");
        assert!(list[0].supports_persian_arabic());
        assert!(list[0].is_variable);
        assert!(list[0].has_italic);
        assert_eq!(list[0].weights, vec![400, 700]);
    }

    #[test]
    fn nerd_fonts_catalog_is_populated() {
        let list = nerd_fonts_catalog();
        assert!(list.len() >= 25);
        assert!(list.iter().any(|f| f.archive_name.as_deref() == Some("JetBrainsMono")));
    }
}
