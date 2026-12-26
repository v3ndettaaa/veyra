use crate::store::{AppImageOverride, SandboxMode};
use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use veyra_core::{run_capture, sniff_icon_extension};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct DesktopEntry {
    pub path: Option<PathBuf>,
    pub name: String,
    pub exec: String,
    pub icon: Option<String>,
    pub comment: Option<String>,
    pub generic_name: Option<String>,
    pub categories: Vec<String>,
    pub mime_types: Vec<String>,
    pub startup_wm_class: Option<String>,
    pub startup_notify: bool,
    pub version: Option<String>,
    pub homepage: Option<String>,
    pub update_url: Option<String>,
    pub arch: Option<String>,
    pub managed_by: Option<String>,
    pub no_display: bool,
    pub terminal: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ParsedExecOverrides {
    pub env_vars: Vec<(String, String)>,
    pub sandbox: SandboxMode,
    pub extract_and_run: bool,
    pub extra_args: Vec<String>,
}

/// Parses custom environment variables, sandbox wrappers, `--appimage-extract-and-run`,
/// and extra CLI flags from an existing `.desktop` `Exec=` line (ignoring `%U`/`%F` codes).
pub fn parse_exec_launch_overrides(exec_line: &str) -> ParsedExecOverrides {
    let mut out = ParsedExecOverrides::default();
    let mut rest = exec_line.trim();
    if rest.is_empty() {
        return out;
    }

    if let Some(after_env) = rest.strip_prefix("env ") {
        rest = after_env.trim_start();
        while let Some((token, tail)) = split_shell_token(rest) {
            if let Some((k, v)) = token.split_once('=')
                && !k.is_empty()
                && !k.starts_with('/')
                && !k.starts_with('-')
            {
                out.env_vars.push((k.to_string(), v.to_string()));
                rest = tail.trim_start();
            } else {
                break;
            }
        }
    }

    if let Some(after) = rest.strip_prefix("firejail ") {
        out.sandbox = SandboxMode::Firejail;
        rest = after.trim_start();
    } else if let Some(after) = rest.strip_prefix("bwrap ") {
        out.sandbox = SandboxMode::Bubblewrap;
        rest = after.trim_start();
        // Skip bwrap wrapper flags until we hit the executable path
        while let Some((tok, tail)) = split_shell_token(rest) {
            if tok.starts_with('/') && !matches!(tok.as_str(), "/" | "/dev" | "/proc" | "/tmp") {
                break;
            }
            rest = tail.trim_start();
        }
    }

    // Consume executable path token
    let Some((_, mut args_tail)) = split_shell_token(rest) else {
        return out;
    };

    while let Some((tok, tail)) = split_shell_token(args_tail) {
        args_tail = tail;
        if tok == "--appimage-extract-and-run" {
            out.extract_and_run = true;
            continue;
        }
        // Skip standard Desktop Entry Exec field codes (%U, %u, %F, %f, %i, %c, %k)
        if tok.len() == 2 && tok.starts_with('%') {
            continue;
        }
        if !tok.is_empty() {
            out.extra_args.push(tok);
        }
    }

    out
}

impl DesktopEntry {
    /// Extracts the primary executable path from an `Exec=` line, unquoting it.
    pub fn exec_binary(&self) -> Option<PathBuf> {
        let trimmed = self.exec.trim();
        if trimmed.is_empty() {
            return None;
        }
        // Skip leading `env KEY=VAL ...` prefix if present
        let mut rest = trimmed;
        if let Some(after_env) = rest.strip_prefix("env ") {
            rest = after_env.trim_start();
            while let Some((token, tail)) = split_shell_token(rest) {
                if token.contains('=') && !token.starts_with('/') && !token.starts_with('"') {
                    rest = tail.trim_start();
                } else {
                    break;
                }
            }
        }
        // Skip optional bwrap / firejail prefixes
        for wrapper in ["firejail ", "bwrap "] {
            if let Some(after) = rest.strip_prefix(wrapper) {
                rest = after.trim_start();
            }
        }

        let (first, _) = split_shell_token(rest)?;
        if first.is_empty() {
            return None;
        }
        Some(PathBuf::from(first))
    }
}

fn split_shell_token(s: &str) -> Option<(String, &str)> {
    let s = s.trim_start();
    if s.is_empty() {
        return None;
    }
    if let Some(inner) = s.strip_prefix('"') {
        let mut token = String::new();
        let mut chars = inner.char_indices();
        while let Some((idx, ch)) = chars.next() {
            if ch == '"' {
                return Some((token, &inner[idx + 1..]));
            }
            if ch == '\\'
                && let Some((_, esc)) = chars.next()
            {
                token.push(esc);
                continue;
            }
            token.push(ch);
        }
        Some((token, ""))
    } else if let Some(inner) = s.strip_prefix('\'') {
        if let Some(end) = inner.find('\'') {
            Some((inner[..end].to_string(), &inner[end + 1..]))
        } else {
            Some((inner.to_string(), ""))
        }
    } else if let Some(space) = s.find(char::is_whitespace) {
        Some((s[..space].to_string(), &s[space..]))
    } else {
        Some((s.to_string(), ""))
    }
}

pub fn parse_desktop_file(path: &Path) -> Result<DesktopEntry> {
    let content =
        fs::read_to_string(path).with_context(|| format!("reading {}", path.display()))?;
    let mut entry = parse_desktop_str(&content);
    entry.path = Some(path.to_path_buf());
    Ok(entry)
}

pub fn parse_desktop_str(content: &str) -> DesktopEntry {
    let mut in_main = false;
    let mut kv: BTreeMap<String, String> = BTreeMap::new();

    for raw_line in content.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if line.starts_with('[') && line.ends_with(']') {
            in_main = line == "[Desktop Entry]";
            continue;
        }
        if !in_main {
            continue;
        }
        if let Some((k, v)) = line.split_once('=') {
            let key = k.trim();
            // Skip localized overrides like Name[fr] so primary English keys win
            if !key.contains('[') {
                kv.entry(key.to_string())
                    .or_insert_with(|| v.trim().to_string());
            }
        }
    }

    let split_semi = |key: &str| -> Vec<String> {
        kv.get(key)
            .map(|v| {
                v.split(';')
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(String::from)
                    .collect()
            })
            .unwrap_or_default()
    };

    DesktopEntry {
        path: None,
        name: kv.get("Name").cloned().unwrap_or_default(),
        exec: kv.get("Exec").cloned().unwrap_or_default(),
        icon: kv.get("Icon").cloned().filter(|s| !s.is_empty()),
        comment: kv.get("Comment").cloned().filter(|s| !s.is_empty()),
        generic_name: kv.get("GenericName").cloned().filter(|s| !s.is_empty()),
        categories: split_semi("Categories"),
        mime_types: split_semi("MimeType"),
        startup_wm_class: kv.get("StartupWMClass").cloned().filter(|s| !s.is_empty()),
        startup_notify: kv
            .get("StartupNotify")
            .is_some_and(|v| v.eq_ignore_ascii_case("true")),
        version: kv
            .get("X-AppImage-Version")
            .or_else(|| kv.get("Version"))
            .cloned()
            .filter(|s| !s.is_empty() && s != "1.0"),
        homepage: kv.get("X-AppImage-Homepage").cloned().filter(|s| !s.is_empty()),
        update_url: kv
            .get("X-AppImage-UpdateURL")
            .cloned()
            .filter(|s| !s.is_empty()),
        arch: kv.get("X-AppImage-Arch").cloned().filter(|s| !s.is_empty()),
        managed_by: kv.get("X-Managed-By").cloned().filter(|s| !s.is_empty()),
        no_display: kv
            .get("NoDisplay")
            .is_some_and(|v| v.eq_ignore_ascii_case("true")),
        terminal: kv
            .get("Terminal")
            .is_some_and(|v| v.eq_ignore_ascii_case("true")),
    }
}

pub fn generate_desktop_file(
    app_name: &str,
    binary_path: &Path,
    icon_value: Option<&str>,
    extracted: Option<&DesktopEntry>,
    ov: &AppImageOverride,
    version: Option<&str>,
    update_url: Option<&str>,
) -> String {
    let mut exec_parts = Vec::new();
    if !ov.env_vars.is_empty() {
        exec_parts.push("env".to_string());
        for (k, v) in &ov.env_vars {
            if !k.trim().is_empty() {
                exec_parts.push(format!("{k}={v}"));
            }
        }
    }

    match ov.sandbox {
        SandboxMode::None => {}
        SandboxMode::Firejail => exec_parts.push("firejail".to_string()),
        SandboxMode::Bubblewrap => {
            exec_parts.push("bwrap --dev-bind / / --unshare-pid".to_string());
        }
    }

    let quoted_bin = format!("\"{}\"", binary_path.display());
    exec_parts.push(quoted_bin);

    if ov.extract_and_run {
        exec_parts.push("--appimage-extract-and-run".to_string());
    }
    let mut has_field_code = false;
    for arg in &ov.extra_args {
        if !arg.trim().is_empty() {
            if arg.contains("%u")
                || arg.contains("%U")
                || arg.contains("%f")
                || arg.contains("%F")
            {
                has_field_code = true;
            }
            exec_parts.push(arg.clone());
        }
    }
    if !has_field_code {
        exec_parts.push("%U".to_string());
    }

    let mut out = String::new();
    out.push_str("[Desktop Entry]\n");
    out.push_str("Type=Application\n");
    out.push_str(&format!("Name={app_name}\n"));
    out.push_str(&format!("Exec={}\n", exec_parts.join(" ")));
    if let Some(icon) = icon_value.filter(|s| !s.is_empty()) {
        out.push_str(&format!("Icon={icon}\n"));
    }
    if let Some(comment) = extracted.and_then(|e| e.comment.as_deref()) {
        out.push_str(&format!("Comment={comment}\n"));
    }
    if let Some(generic) = extracted.and_then(|e| e.generic_name.as_deref()) {
        out.push_str(&format!("GenericName={generic}\n"));
    }
    if let Some(wm) = extracted.and_then(|e| e.startup_wm_class.as_deref()) {
        out.push_str(&format!("StartupWMClass={wm}\n"));
    }
    if extracted.is_some_and(|e| e.startup_notify) {
        out.push_str("StartupNotify=true\n");
    }
    let cats = extracted
        .map(|e| e.categories.as_slice())
        .filter(|c| !c.is_empty());
    if let Some(cats) = cats {
        out.push_str(&format!("Categories={};\n", cats.join(";")));
    } else {
        out.push_str("Categories=Utility;\n");
    }
    if let Some(mimes) = extracted
        .map(|e| e.mime_types.as_slice())
        .filter(|m| !m.is_empty())
    {
        out.push_str(&format!("MimeType={};\n", mimes.join(";")));
    }
    out.push_str(&format!(
        "Terminal={}\n",
        extracted.is_some_and(|e| e.terminal)
    ));
    if let Some(ver) = version {
        out.push_str(&format!("X-AppImage-Version={ver}\n"));
    }
    if let Some(hp) = extracted.and_then(|e| e.homepage.as_deref()) {
        out.push_str(&format!("X-AppImage-Homepage={hp}\n"));
    }
    if let Some(url) = update_url {
        out.push_str(&format!("X-AppImage-UpdateURL={url}\n"));
    }
    out.push_str("X-Managed-By=Veyra\n");
    out
}

/// Safely extracts the root `.desktop` file and `.DirIcon` / top-level icon from a Type 2
/// AppImage using `unsquashfs` (never executing the AppImage binary itself).
pub fn extract_appimage_metadata(
    appimage_path: &Path,
    squashfs_offset: Option<u64>,
    slug: &str,
) -> (Option<DesktopEntry>, Option<PathBuf>) {
    let Some(offset) = squashfs_offset else {
        return (None, None);
    };

    let tmp_dir = std::env::temp_dir().join(format!(
        "veyra-extract-{}-{}",
        slug,
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&tmp_dir);
    if fs::create_dir_all(&tmp_dir).is_err() {
        return (None, None);
    }

    let offset_str = offset.to_string();
    let app_str = appimage_path.to_string_lossy().to_string();
    let dest_str = tmp_dir.to_string_lossy().to_string();

    // Extract only top-level desktop & icon files (fast, tiny I/O!)
    let _ = run_capture(
        "unsquashfs",
        &[
            "-o",
            &offset_str,
            "-f",
            "-d",
            &dest_str,
            &app_str,
            "*.desktop",
            ".DirIcon",
            "*.png",
            "*.svg",
        ],
    );

    let mut found_desktop = None;
    let mut found_icon_src = None;

    if let Ok(entries) = fs::read_dir(&tmp_dir) {
        for entry in entries.flatten() {
            let p = entry.path();
            if p.is_file() {
                let fname = p.file_name().and_then(|n| n.to_str()).unwrap_or("");
                if fname.ends_with(".desktop") && found_desktop.is_none() {
                    found_desktop = parse_desktop_file(&p).ok();
                } else if (fname == ".DirIcon"
                    || fname.ends_with(".svg")
                    || fname.ends_with(".png"))
                    && found_icon_src.is_none()
                {
                    found_icon_src = Some(p);
                }
            }
        }
    }

    // Install extracted icon into ~/.local/share/veyra/icons/<slug>.<ext>
    let mut installed_icon = None;
    if let Some(icon_src) = found_icon_src {
        let icons_dir = veyra_core::VeyraConfig::data_dir().join("icons");
        if fs::create_dir_all(&icons_dir).is_ok() {
            let ext = sniff_icon_extension(&icon_src)
                .or_else(|| {
                    icon_src
                        .extension()
                        .and_then(|e| e.to_str())
                        .filter(|e| *e == "svg" || *e == "png")
                })
                .unwrap_or("png");
            let dest = icons_dir.join(format!("{slug}.{ext}"));
            if fs::copy(&icon_src, &dest).is_ok() {
                installed_icon = Some(dest);
            }
        }
    }

    let _ = fs::remove_dir_all(&tmp_dir);
    (found_desktop, installed_icon)
}

/// Safely extracts and caches a preview icon for an unintegrated Type 2 AppImage into
/// `~/.cache/veyra/icons/<id>.<png|svg>` without ever executing the AppImage binary.
pub fn extract_cached_preview_icon(
    appimage_path: &Path,
    squashfs_offset: Option<u64>,
    id: &str,
) -> Option<PathBuf> {
    let cache_dir = dirs::cache_dir()?.join("veyra").join("icons");
    for ext in ["png", "svg", "webp", "jpg"] {
        let existing = cache_dir.join(format!("{id}.{ext}"));
        if existing.is_file() {
            return Some(existing);
        }
    }
    let offset = squashfs_offset?;

    let tmp_dir = std::env::temp_dir().join(format!("veyra-ic-{}-{}", id, std::process::id()));
    let _ = fs::remove_dir_all(&tmp_dir);
    fs::create_dir_all(&tmp_dir).ok()?;

    let offset_str = offset.to_string();
    let app_str = appimage_path.to_string_lossy().to_string();
    let dest_str = tmp_dir.to_string_lossy().to_string();

    // Extract root icon candidates safely via unsquashfs (top-level only, super fast)
    let _ = run_capture(
        "unsquashfs",
        &[
            "-o",
            &offset_str,
            "-f",
            "-d",
            &dest_str,
            &app_str,
            ".DirIcon",
            "*.png",
            "*.svg",
        ],
    );

    let mut png_pick: Option<PathBuf> = None;
    let mut svg_pick: Option<PathBuf> = None;
    let mut diricon_pick: Option<PathBuf> = None;

    if let Ok(entries) = fs::read_dir(&tmp_dir) {
        for entry in entries.flatten() {
            let p = entry.path();
            if !p.is_file() {
                continue;
            }
            let fname = p.file_name().and_then(|n| n.to_str()).unwrap_or("");
            if fname == ".DirIcon" {
                diricon_pick = Some(p);
            } else if fname.ends_with(".png") && png_pick.is_none() {
                png_pick = Some(p);
            } else if fname.ends_with(".svg") && svg_pick.is_none() {
                svg_pick = Some(p);
            }
        }
    }

    let picked = png_pick.or(diricon_pick).or(svg_pick);
    let mut cached = None;
    if let Some(src) = picked
        && let Some(ext) = sniff_icon_extension(&src)
        && fs::create_dir_all(&cache_dir).is_ok()
    {
        let dest = cache_dir.join(format!("{id}.{ext}"));
        if fs::copy(&src, &dest).is_ok() {
            cached = Some(dest);
        }
    }

    let _ = fs::remove_dir_all(&tmp_dir);
    cached
}

pub fn user_applications_dir() -> PathBuf {
    dirs::data_local_dir()
        .unwrap_or_else(|| PathBuf::from(".local/share"))
        .join("applications")
}

pub fn refresh_desktop_database() {
    let dir = user_applications_dir();
    let _ = run_capture("update-desktop-database", &[&dir.to_string_lossy()]);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_appmanager_desktop_entry() {
        let sample = r#"[Desktop Entry]
Name=veditor
Exec="/home/v3/Applications/veditor" --no-sandbox %U
Type=Application
Icon=veditor
X-AppImage-Version=11.1.0
Categories=Office;
X-AppImage-UpdateURL=https://github.com/v3ndettaaa/veditor
"#;
        let entry = parse_desktop_str(sample);
        assert_eq!(entry.name, "veditor");
        assert_eq!(entry.version.as_deref(), Some("11.1.0"));
        assert_eq!(
            entry.exec_binary().unwrap(),
            PathBuf::from("/home/v3/Applications/veditor")
        );
        assert_eq!(
            entry.update_url.as_deref(),
            Some("https://github.com/v3ndettaaa/veditor")
        );
    }

    #[test]
    fn generates_veyra_desktop_with_env_and_args() {
        let ov = AppImageOverride {
            extra_args: vec!["--ozone-platform=wayland".into()],
            env_vars: vec![("ELECTRON_OZONE_PLATFORM_HINT".into(), "auto".into())],
            extract_and_run: true,
            ..Default::default()
        };

        let content = generate_desktop_file(
            "Veditor",
            Path::new("/home/v3/Applications/veditor"),
            Some("veditor"),
            None,
            &ov,
            Some("11.1.0"),
            Some("https://github.com/v3ndettaaa/veditor"),
        );
        assert!(content.contains("Exec=env ELECTRON_OZONE_PLATFORM_HINT=auto \"/home/v3/Applications/veditor\" --appimage-extract-and-run --ozone-platform=wayland %U"));
        assert!(content.contains("X-Managed-By=Veyra"));
    }
}
