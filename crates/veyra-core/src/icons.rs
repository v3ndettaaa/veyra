use crate::config::VeyraConfig;
use crate::exec::run_capture;
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

/// Supported raster & vector icon formats rendered natively by GPUI `img(PathBuf)`.
pub fn is_supported_icon_ext(ext: &str) -> bool {
    matches!(
        ext.to_ascii_lowercase().as_str(),
        "png" | "svg" | "webp" | "jpg" | "jpeg" | "ico"
    )
}

/// Inspects magic bytes of an extracted icon file (e.g. AppImage `.DirIcon`) to determine
/// the proper extension GPUI expects (`"png"`, `"svg"`, `"jpg"`, or `"webp"`).
pub fn sniff_icon_extension(path: &Path) -> Option<&'static str> {
    let bytes = fs::read(path).ok()?;
    if bytes.len() >= 8 && &bytes[..8] == b"\x89PNG\r\n\x1a\n" {
        return Some("png");
    }
    if bytes.len() >= 12 && &bytes[..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        return Some("webp");
    }
    if bytes.len() >= 3 && bytes[0] == 0xFF && bytes[1] == 0xD8 && bytes[2] == 0xFF {
        return Some("jpg");
    }
    let head = String::from_utf8_lossy(&bytes[..bytes.len().min(512)]);
    let lower = head.to_ascii_lowercase();
    if lower.contains("<svg") || (lower.contains("<?xml") && lower.contains("svg")) {
        return Some("svg");
    }
    None
}

/// Fast, one-pass XDG icon theme resolver for Linux desktops.
/// Builds an in-memory map across user icons, Flatpak exports, active icon theme, `hicolor`,
/// and `/usr/share/pixmaps` so resolving hundreds of apps takes milliseconds.
#[derive(Debug, Default)]
pub struct IconResolver {
    /// Exact lowercase stem -> resolved file path (higher priority directories inserted first).
    exact: HashMap<String, PathBuf>,
    /// Secondary fallback keyed by last reverse-DNS component (e.g. `org.gnome.Calculator` -> `calculator`).
    short: HashMap<String, PathBuf>,
}

impl IconResolver {
    pub fn build() -> Self {
        let mut resolver = Self::default();
        let active_theme = detect_active_icon_theme();

        let mut direct_dirs: Vec<PathBuf> = Vec::new();
        let mut theme_roots: Vec<PathBuf> = Vec::new();

        // 1. Veyra's own extracted & cached icons (highest priority)
        direct_dirs.push(VeyraConfig::data_dir().join("icons"));
        if let Some(cache) = dirs::cache_dir() {
            direct_dirs.push(cache.join("veyra").join("icons"));
        }

        // 2. User-local direct icon drops (AppManager, Gear Lever, custom launchers)
        if let Some(data) = dirs::data_local_dir() {
            let local_icons = data.join("icons");
            direct_dirs.push(local_icons.clone());
            if let Some(ref theme) = active_theme {
                theme_roots.push(local_icons.join(theme));
            }
            theme_roots.push(local_icons.join("hicolor"));
            theme_roots.push(local_icons.join("Papirus-Dark"));
            theme_roots.push(local_icons.join("Papirus"));

            // User Flatpak exported icons
            theme_roots.push(data.join("flatpak/exports/share/icons/hicolor"));
        }

        // 3. System Flatpak exported icons
        theme_roots.push(PathBuf::from("/var/lib/flatpak/exports/share/icons/hicolor"));

        // 4. Active desktop icon theme & standard fallbacks in /usr/share/icons
        let sys_icons = PathBuf::from("/usr/share/icons");
        if let Some(ref theme) = active_theme {
            theme_roots.push(sys_icons.join(theme));
        }
        for fallback in [
            "hicolor",
            "Papirus-Dark",
            "Papirus",
            "Adwaita",
            "breeze-dark",
            "breeze",
        ] {
            let candidate = sys_icons.join(fallback);
            if !theme_roots.contains(&candidate) {
                theme_roots.push(candidate);
            }
        }

        // Scan direct folders first
        for dir in &direct_dirs {
            resolver.index_flat_dir(dir);
        }

        // Scan theme subdirs in crisp resolution preference order (prefer PNG sizes first, then scalable SVG)
        const SUBDIRS: &[&str] = &[
            "128x128/apps",
            "64x64/apps",
            "256x256/apps",
            "48x48/apps",
            "scalable/apps",
            "32x32/apps",
            "512x512/apps",
            "64x64@2x/apps",
            "48x48@2x/apps",
            "apps/64",
            "apps/48",
            "apps/scalable",
            "128x128",
            "64x64",
            "48x48",
            "scalable",
        ];

        for root in &theme_roots {
            if !root.is_dir() {
                continue;
            }
            for sub in SUBDIRS {
                resolver.index_flat_dir(&root.join(sub));
            }
        }

        // 5. Legacy /usr/share/pixmaps fallback
        resolver.index_flat_dir(Path::new("/usr/share/pixmaps"));

        resolver
    }

    fn index_flat_dir(&mut self, dir: &Path) {
        let Ok(entries) = fs::read_dir(dir) else {
            return;
        };

        // Two-pass inside a directory so PNG wins over SVG if both exist at the same priority level
        let mut svgs = Vec::new();
        for entry in entries.flatten() {
            let path = entry.path();
            if !path.is_file() {
                continue;
            }
            let Some(ext) = path.extension().and_then(|e| e.to_str()) else {
                continue;
            };
            if !is_supported_icon_ext(ext) {
                continue;
            }
            if ext.eq_ignore_ascii_case("svg") {
                svgs.push(path);
            } else {
                self.insert_path(path);
            }
        }
        for path in svgs {
            self.insert_path(path);
        }
    }

    fn insert_path(&mut self, path: PathBuf) {
        let Some(stem) = path.file_stem().and_then(|s| s.to_str()) else {
            return;
        };
        let key = stem.to_ascii_lowercase();
        if key.is_empty() || key.ends_with("-symbolic") {
            return;
        }
        self.exact.entry(key.clone()).or_insert_with(|| path.clone());
        if let Some(tail) = key.rsplit('.').next()
            && tail != key
            && tail.len() >= 3
        {
            self.short.entry(tail.to_string()).or_insert(path);
        }
    }

    /// Resolves an XDG `Icon=` name or absolute path to an existing GPUI-renderable file.
    pub fn resolve(&self, icon_spec: &str) -> Option<PathBuf> {
        let trimmed = icon_spec.trim();
        if trimmed.is_empty() {
            return None;
        }

        // Direct path (common in AppManager / custom `.desktop` entries)
        if trimmed.starts_with('/') {
            let p = PathBuf::from(trimmed);
            if p.is_file()
                && p.extension()
                    .and_then(|e| e.to_str())
                    .is_some_and(is_supported_icon_ext)
            {
                return Some(p);
            }
            // Sometimes Icon= points to `/path/without/ext`
            for ext in ["png", "svg", "webp", "jpg"] {
                let with_ext = PathBuf::from(format!("{trimmed}.{ext}"));
                if with_ext.is_file() {
                    return Some(with_ext);
                }
            }
            return None;
        }

        // Strip trailing file extension if user/app wrote `foo.png` as a theme name
        let clean = trimmed
            .strip_suffix(".png")
            .or_else(|| trimmed.strip_suffix(".svg"))
            .or_else(|| trimmed.strip_suffix(".xpm"))
            .unwrap_or(trimmed);
        let lower = clean.to_ascii_lowercase();

        if let Some(hit) = self.exact.get(&lower) {
            return Some(hit.clone());
        }
        // Try replacing spaces/underscores with hyphens or vice versa
        let dashed = lower.replace([' ', '_'], "-");
        if let Some(hit) = self.exact.get(&dashed) {
            return Some(hit.clone());
        }
        let compact = lower.replace([' ', '_', '-'], "");
        if let Some(hit) = self.exact.get(&compact) {
            return Some(hit.clone());
        }
        if let Some(tail) = lower.rsplit('.').next()
            && let Some(hit) = self.exact.get(tail).or_else(|| self.short.get(tail))
        {
            return Some(hit.clone());
        }
        self.short.get(&lower).cloned()
    }
}

fn detect_active_icon_theme() -> Option<String> {
    if let Ok(out) = run_capture(
        "gsettings",
        &["get", "org.gnome.desktop.interface", "icon-theme"],
    ) && out.success()
    {
        let cleaned = out.stdout.trim().trim_matches('\'').trim_matches('"').trim();
        if !cleaned.is_empty() {
            return Some(cleaned.to_string());
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_indexed_png_over_svg_and_handles_reverse_dns() {
        let tmp = std::env::temp_dir().join(format!("veyra-icon-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&tmp);
        fs::create_dir_all(&tmp).unwrap();
        let png = tmp.join("org.example.MyApp.png");
        let svg = tmp.join("org.example.MyApp.svg");
        fs::write(&png, b"\x89PNG\r\n\x1a\n").unwrap();
        fs::write(&svg, b"<svg></svg>").unwrap();

        let mut r = IconResolver::default();
        r.index_flat_dir(&tmp);

        assert_eq!(r.resolve("org.example.MyApp"), Some(png.clone()));
        assert_eq!(r.resolve("myapp"), Some(png.clone()));
        assert_eq!(sniff_icon_extension(&png), Some("png"));
        assert_eq!(sniff_icon_extension(&svg), Some("svg"));

        let _ = fs::remove_dir_all(&tmp);
    }
}
