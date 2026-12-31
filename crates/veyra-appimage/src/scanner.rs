use crate::desktop::{
    DesktopEntry, extract_appimage_metadata, generate_desktop_file, parse_desktop_file,
    refresh_desktop_database, user_applications_dir,
};
use crate::elf::{AppImageKind, UpdateInfo, probe_appimage};
use crate::store::{AppImageOverride, AppImageStore};
use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs;
use std::path::PathBuf;
use veyra_core::{AppImageConfig, IconResolver, config::ensure_unmanaged, spawn_detached};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AppImageStatus {
    Managed,
    IntegratedExternal,
    InboxUnorganized,
}

impl AppImageStatus {
    pub fn label(self) -> &'static str {
        match self {
            Self::Managed => "Managed",
            Self::IntegratedExternal => "Integrated",
            Self::InboxUnorganized => "Inbox",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppImageItem {
    pub id: String,
    pub family_key: String,
    pub display_name: String,
    pub path: PathBuf,
    pub size_bytes: u64,
    pub modified_epoch: i64,
    pub kind: AppImageKind,
    pub arch: String,
    pub version: Option<String>,
    pub comment: Option<String>,
    pub categories: Vec<String>,
    pub icon_path: Option<String>,
    #[serde(default)]
    pub resolved_icon: Option<PathBuf>,
    pub desktop_file: Option<PathBuf>,
    pub status: AppImageStatus,
    pub squashfs_offset: Option<u64>,
    pub embedded_update_info: Option<UpdateInfo>,
    pub desktop_update_url: Option<String>,
    pub overrides: AppImageOverride,
}

impl AppImageItem {
    pub fn effective_update_info(&self) -> Option<UpdateInfo> {
        if let Some(custom) = &self.overrides.custom_update_source
            && let Some(parsed) = UpdateInfo::parse(custom)
        {
            return Some(parsed);
        }
        if let Some(emb) = &self.embedded_update_info {
            return Some(emb.clone());
        }
        self.desktop_update_url
            .as_deref()
            .and_then(UpdateInfo::parse)
    }

    pub fn supports_zsync(&self) -> bool {
        self.effective_update_info()
            .is_some_and(|u| u.supports_zsync())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DuplicateGroup {
    pub family_key: String,
    pub display_name: String,
    pub items: Vec<PathBuf>,
    pub reclaimable_bytes: u64,
}

#[derive(Debug, Clone, Default)]
pub struct ScanReport {
    pub items: Vec<AppImageItem>,
    pub managed_count: usize,
    pub inbox_count: usize,
    pub total_bytes: u64,
    pub duplicates: Vec<DuplicateGroup>,
}

pub struct AppImageManager {
    pub config: AppImageConfig,
    pub store: AppImageStore,
}

impl AppImageManager {
    pub fn new(config: AppImageConfig) -> Self {
        Self {
            config,
            store: AppImageStore::load_or_default(),
        }
    }

    pub fn scan(&self) -> ScanReport {
        let managed_dir = self.config.managed_dir_path();
        let desktop_index = index_user_desktop_entries();
        let icon_resolver = IconResolver::build();
        let mut seen_canonical: HashSet<PathBuf> = HashSet::new();
        let mut items = Vec::new();

        // 1. Collect candidate files from configured scan dirs (depth 1) + desktop Exec targets
        let mut candidates: Vec<PathBuf> = Vec::new();
        for dir in self.config.scan_dir_paths() {
            if let Ok(read_dir) = fs::read_dir(&dir) {
                for entry in read_dir.flatten() {
                    let path = entry.path();
                    if path.is_file() {
                        let fname = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
                        if fname.starts_with('.')
                            || fname.ends_with(".veyra-rollback")
                            || fname.ends_with(".veyra-updating")
                            || fname.ends_with(".zsync")
                        {
                            continue;
                        }
                        candidates.push(path);
                    }
                }
            }
        }
        for target in desktop_index.keys() {
            if target.is_file() {
                candidates.push(target.clone());
            }
        }

        // 2. Probe every candidate for AppImage Type 1/2 signatures
        for path in candidates {
            let canon = fs::canonicalize(&path).unwrap_or_else(|_| path.clone());
            if !seen_canonical.insert(canon.clone()) {
                continue;
            }
            let Ok(Some(probe)) = probe_appimage(&path) else {
                continue;
            };

            let meta = match fs::metadata(&path) {
                Ok(m) => m,
                Err(_) => continue,
            };
            let size_bytes = meta.len();
            let modified_epoch = meta
                .modified()
                .ok()
                .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                .map(|d| d.as_secs() as i64)
                .unwrap_or(0);

            let desktop = desktop_index
                .get(&canon)
                .or_else(|| desktop_index.get(&path))
                .cloned();

            let file_stem = path
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("AppImage")
                .to_string();

            let raw_name = desktop
                .as_ref()
                .map(|d| d.name.clone())
                .filter(|n| !n.is_empty())
                .unwrap_or_else(|| clean_display_name(&file_stem));

            let id = slugify(&canon.to_string_lossy());
            let overrides = self.store.get(&id);
            let display_name = overrides
                .custom_name
                .clone()
                .filter(|s| !s.is_empty())
                .unwrap_or(raw_name);

            let version = desktop
                .as_ref()
                .and_then(|d| d.version.clone())
                .or_else(|| extract_version_from_filename(&file_stem));

            let in_managed_dir = path.starts_with(&managed_dir);
            let status = if in_managed_dir && desktop.is_some() {
                AppImageStatus::Managed
            } else if desktop.is_some() {
                AppImageStatus::IntegratedExternal
            } else if in_managed_dir {
                AppImageStatus::Managed
            } else {
                AppImageStatus::InboxUnorganized
            };

            let family_key = normalize_family_key(&display_name, &file_stem);
            let icon_spec = desktop.as_ref().and_then(|d| d.icon.clone());
            let resolved_icon = icon_spec
                .as_deref()
                .and_then(|s| icon_resolver.resolve(s))
                .or_else(|| icon_resolver.resolve(&id))
                .or_else(|| icon_resolver.resolve(&display_name))
                .or_else(|| icon_resolver.resolve(&family_key));

            items.push(AppImageItem {
                id,
                family_key,
                display_name,
                path,
                size_bytes,
                modified_epoch,
                kind: probe.kind,
                arch: probe.arch,
                version,
                comment: desktop.as_ref().and_then(|d| d.comment.clone()),
                categories: desktop
                    .as_ref()
                    .map(|d| d.categories.clone())
                    .unwrap_or_default(),
                icon_path: icon_spec,
                resolved_icon,
                desktop_file: desktop.as_ref().and_then(|d| d.path.clone()),
                status,
                squashfs_offset: probe.squashfs_offset,
                embedded_update_info: probe.update_info,
                desktop_update_url: desktop.as_ref().and_then(|d| d.update_url.clone()),
                overrides,
            });
        }

        // Sort: pinned first, Managed/Integrated before Inbox, then alphabetically
        items.sort_by(|a, b| {
            b.overrides
                .pinned
                .cmp(&a.overrides.pinned)
                .then_with(|| status_rank(a.status).cmp(&status_rank(b.status)))
                .then_with(|| {
                    a.display_name
                        .to_lowercase()
                        .cmp(&b.display_name.to_lowercase())
                })
        });

        let managed_count = items
            .iter()
            .filter(|i| i.status != AppImageStatus::InboxUnorganized)
            .count();
        let inbox_count = items.len() - managed_count;
        let total_bytes = items.iter().map(|i| i.size_bytes).sum();

        // Group duplicate/older AppImage versions (e.g. multiple veditor downloads)
        let mut by_family: BTreeMap<String, Vec<&AppImageItem>> = BTreeMap::new();
        for item in &items {
            by_family
                .entry(item.family_key.clone())
                .or_default()
                .push(item);
        }
        let mut duplicates = Vec::new();
        for (family_key, mut group) in by_family {
            if group.len() < 2 {
                continue;
            }
            // Keep managed/newest first; remaining are reclaimable candidates
            group.sort_by(|a, b| {
                status_rank(a.status)
                    .cmp(&status_rank(b.status))
                    .then_with(|| b.modified_epoch.cmp(&a.modified_epoch))
            });
            let reclaimable: u64 = group.iter().skip(1).map(|i| i.size_bytes).sum();
            duplicates.push(DuplicateGroup {
                family_key,
                display_name: group[0].display_name.clone(),
                items: group.into_iter().map(|i| i.path.clone()).collect(),
                reclaimable_bytes: reclaimable,
            });
        }

        ScanReport {
            items,
            managed_count,
            inbox_count,
            total_bytes,
            duplicates,
        }
    }

    /// Moves/copies an inbox AppImage into `managed_dir`, sets +x permissions,
    /// extracts icon & `.desktop` metadata safely via `unsquashfs`, and integrates it.
    pub fn integrate(&mut self, item: &AppImageItem) -> Result<PathBuf> {
        let slug = slugify(&item.display_name);
        let apps_dir = user_applications_dir();
        let desktop_path = apps_dir.join(format!("veyra-{slug}.desktop"));
        ensure_unmanaged(&desktop_path)?;
        ensure_unmanaged(&AppImageStore::store_path())?;
        let managed_dir = self.config.managed_dir_path();
        fs::create_dir_all(&managed_dir)
            .with_context(|| format!("creating {}", managed_dir.display()))?;

        let dest_path = if item.path.starts_with(&managed_dir) {
            item.path.clone()
        } else {
            let target = managed_dir.join(format!("{}.AppImage", slug));
            if target != item.path && fs::rename(&item.path, &target).is_err() {
                fs::copy(&item.path, &target)?;
                let _ = fs::remove_file(&item.path);
            }
            target
        };

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mut perms = fs::metadata(&dest_path)?.permissions();
            perms.set_mode(0o755);
            fs::set_permissions(&dest_path, perms)?;
        }

        let (extracted_desktop, extracted_icon) = if self.config.auto_extract_icons {
            extract_appimage_metadata(&dest_path, item.squashfs_offset, &slug)
        } else {
            (None, None)
        };

        let icon_str = extracted_icon
            .as_ref()
            .map(|p| p.to_string_lossy().to_string())
            .or_else(|| item.icon_path.clone());

        let desktop_name = extracted_desktop
            .as_ref()
            .map(|d| d.name.clone())
            .filter(|n| !n.is_empty())
            .unwrap_or_else(|| item.display_name.clone());

        let new_id = slugify(&fs::canonicalize(&dest_path).unwrap_or(dest_path.clone()).to_string_lossy());
        let ov = self.store.get(&item.id);
        let update_url = ov
            .custom_update_source
            .as_deref()
            .or(item.desktop_update_url.as_deref());

        let desktop_content = generate_desktop_file(
            &desktop_name,
            &dest_path,
            icon_str.as_deref(),
            extracted_desktop.as_ref(),
            &ov,
            item.version.as_deref(),
            update_url,
        );

        fs::create_dir_all(&apps_dir)?;
        ensure_unmanaged(&desktop_path)?;
        fs::write(&desktop_path, desktop_content)?;
        refresh_desktop_database();

        if new_id != item.id {
            self.store.upsert(new_id, ov);
            self.store.remove(&item.id);
            let _ = self.store.save();
        }

        Ok(dest_path)
    }

    /// Rewrites an already-integrated AppImage's `.desktop` entry after settings change.
    pub fn apply_overrides(&mut self, item: &AppImageItem, ov: AppImageOverride) -> Result<()> {
        let slug = slugify(&item.display_name);
        let existing_desktop = item
            .desktop_file
            .as_deref()
            .and_then(|p| parse_desktop_file(p).ok());

        let desktop_path = item
            .desktop_file
            .clone()
            .unwrap_or_else(|| user_applications_dir().join(format!("veyra-{slug}.desktop")));

        ensure_unmanaged(&desktop_path)?;
        ensure_unmanaged(&AppImageStore::store_path())?;
        self.store.upsert(item.id.clone(), ov.clone());
        self.store.save()?;

        let name = ov
            .custom_name
            .as_deref()
            .filter(|s| !s.is_empty())
            .unwrap_or(&item.display_name);

        let update_url = ov
            .custom_update_source
            .as_deref()
            .or(item.desktop_update_url.as_deref());

        let content = generate_desktop_file(
            name,
            &item.path,
            item.icon_path.as_deref(),
            existing_desktop.as_ref(),
            &ov,
            item.version.as_deref(),
            update_url,
        );
        if let Some(parent) = desktop_path.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::write(&desktop_path, content)?;
        refresh_desktop_database();
        Ok(())
    }

    /// Cleanly removes the AppImage binary, its `.desktop` file, rollback backup, and store metadata.
    pub fn uninstall(&mut self, item: &AppImageItem) -> Result<()> {
        if let Some(path) = &item.desktop_file {
            ensure_unmanaged(path)?;
        }
        ensure_unmanaged(&AppImageStore::store_path())?;
        if item.path.exists() {
            fs::remove_file(&item.path)
                .with_context(|| format!("removing {}", item.path.display()))?;
        }
        if let Some(desktop) = &item.desktop_file
            && desktop.exists()
        {
            let _ = fs::remove_file(desktop);
        }
        if let Some(bak) = &item.overrides.rollback_backup
            && bak.exists()
        {
            let _ = fs::remove_file(bak);
        }
        self.store.remove(&item.id);
        let _ = self.store.save();
        refresh_desktop_database();
        Ok(())
    }

    pub fn rollback(&mut self, item: &AppImageItem) -> Result<()> {
        let bak = item
            .overrides
            .rollback_backup
            .as_ref()
            .filter(|p| p.exists())
            .context("No rollback backup available for this AppImage")?;
        fs::copy(bak, &item.path)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mut perms = fs::metadata(&item.path)?.permissions();
            perms.set_mode(0o755);
            fs::set_permissions(&item.path, perms)?;
        }
        Ok(())
    }

    pub fn launch(&self, item: &AppImageItem) -> Result<()> {
        if !item.path.exists() {
            bail!("AppImage file does not exist: {}", item.path.display());
        }
        let mut args = Vec::new();
        if item.overrides.extract_and_run {
            args.push("--appimage-extract-and-run".to_string());
        }
        args.extend(item.overrides.extra_args.clone());

        let program = item.path.to_string_lossy().to_string();
        spawn_detached(&program, &args, &item.overrides.env_vars)
    }
}

fn status_rank(status: AppImageStatus) -> u8 {
    match status {
        AppImageStatus::Managed => 0,
        AppImageStatus::IntegratedExternal => 1,
        AppImageStatus::InboxUnorganized => 2,
    }
}

fn index_user_desktop_entries() -> HashMap<PathBuf, DesktopEntry> {
    let mut map = HashMap::new();
    let dir = user_applications_dir();
    let Ok(entries) = fs::read_dir(&dir) else {
        return map;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("desktop") {
            continue;
        }
        if let Ok(parsed) = parse_desktop_file(&path)
            && let Some(bin) = parsed.exec_binary()
        {
            let canon = fs::canonicalize(&bin).unwrap_or(bin);
            map.insert(canon, parsed);
        }
    }
    map
}

fn clean_display_name(stem: &str) -> String {
    let cleaned = stem
        .replace(['_', '-'], " ")
        .split_whitespace()
        .take_while(|tok| {
            let l = tok.to_lowercase();
            !(l == "x86"
                || l == "x86_64"
                || l == "amd64"
                || l == "linux"
                || l == "appimage"
                || l.chars().next().is_some_and(|c| c.is_ascii_digit()))
        })
        .collect::<Vec<_>>()
        .join(" ");

    if cleaned.trim().is_empty() {
        stem.to_string()
    } else {
        cleaned
    }
}

fn extract_version_from_filename(stem: &str) -> Option<String> {
    for token in stem.split(['-', '_', ' ']) {
        let t = token.trim_start_matches('v').trim_start_matches('V');
        let clean = t.split('(').next().unwrap_or(t);
        if clean.contains('.')
            && clean
                .chars()
                .all(|c| c.is_ascii_digit() || c == '.')
            && clean.chars().next().is_some_and(|c| c.is_ascii_digit())
        {
            return Some(clean.to_string());
        }
    }
    None
}

fn normalize_family_key(display_name: &str, stem: &str) -> String {
    let base = if !display_name.is_empty() {
        display_name
    } else {
        stem
    };
    let mut key = String::new();
    for token in base.split(|c: char| !c.is_alphanumeric()) {
        let lower = token.to_lowercase();
        if lower.is_empty()
            || matches!(
                lower.as_str(),
                "electron" | "desktop" | "linux" | "x86" | "64" | "amd64" | "appimage" | "beta"
            )
            || lower.chars().all(|c| c.is_ascii_digit())
        {
            continue;
        }
        key.push_str(&lower);
    }
    if key.is_empty() {
        slugify(stem)
    } else {
        key
    }
}

pub fn slugify(input: &str) -> String {
    let mut out = String::new();
    let mut prev_dash = false;
    for ch in input.chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_lowercase());
            prev_dash = false;
        } else if !prev_dash && !out.is_empty() {
            out.push('-');
            prev_dash = true;
        }
    }
    out.trim_matches('-').to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn groups_veditor_versions_into_same_family() {
        let a = normalize_family_key("veditor", "veditor_3.2.0_amd64");
        let b = normalize_family_key("veditor electron", "veditor-electron-10.2.0-linux-x86_64");
        assert_eq!(a, "veditor");
        assert_eq!(b, "veditor");
    }

    #[test]
    fn extracts_semver_from_filenames() {
        assert_eq!(
            extract_version_from_filename("veditor-electron-10.2.0-linux-x86_64"),
            Some("10.2.0".to_string())
        );
        assert_eq!(
            extract_version_from_filename("quiet-md-0.2.15-x86_64"),
            Some("0.2.15".to_string())
        );
    }
}
