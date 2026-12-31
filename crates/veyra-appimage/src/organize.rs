use crate::desktop::{
    generate_desktop_file, parse_desktop_file, parse_exec_launch_overrides,
    refresh_desktop_database,
};
use crate::scanner::{AppImageItem, AppImageManager, AppImageStatus, ScanReport};
use crate::store::{AppImageStore, SandboxMode};
use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use veyra_core::{AppImageConfig, VeyraConfig, config::ensure_unmanaged, format_bytes};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MigrationCandidate {
    pub item: AppImageItem,
    pub desktop_path: PathBuf,
    pub source_manager: String,
    pub imported_args: Vec<String>,
    pub imported_env: Vec<(String, String)>,
    pub imported_sandbox: SandboxMode,
    pub imported_extract_and_run: bool,
    pub imported_update_url: Option<String>,
    pub has_external_uninstall_action: bool,
}

impl MigrationCandidate {
    pub fn summary_badges(&self) -> Vec<String> {
        let mut badges = Vec::new();
        if !self.imported_args.is_empty() {
            badges.push(self.imported_args.join(" "));
        }
        if !self.imported_env.is_empty() {
            badges.push(format!("{} env", self.imported_env.len()));
        }
        if self.imported_extract_and_run {
            badges.push("no-FUSE".to_string());
        }
        if self.imported_update_url.is_some() {
            badges.push("Update URL".to_string());
        }
        badges
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InboxCandidate {
    pub item: AppImageItem,
    pub source_dir_label: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DuplicateFileCandidate {
    pub family_name: String,
    pub path: PathBuf,
    pub file_name: String,
    pub size_bytes: u64,
}

#[derive(Debug, Clone, Default)]
pub struct OrganizePlan {
    pub migrate_items: Vec<MigrationCandidate>,
    pub inbox_items: Vec<InboxCandidate>,
    pub duplicate_files: Vec<DuplicateFileCandidate>,
    pub duplicate_reclaimable_bytes: u64,
    pub appmanager_present: bool,
}

impl OrganizePlan {
    pub fn is_empty(&self) -> bool {
        self.migrate_items.is_empty()
            && self.inbox_items.is_empty()
            && self.duplicate_files.is_empty()
    }
}

#[derive(Debug, Clone, Default)]
pub struct OrganizeSelection {
    pub migrate_ids: HashSet<String>,
    pub inbox_ids: HashSet<String>,
    pub clean_duplicates: bool,
}

impl OrganizeSelection {
    pub fn default_for(plan: &OrganizePlan) -> Self {
        Self {
            // Safe, reversible AppManager handover enabled by default; inbox moves & duplicate deletes are opt-in!
            migrate_ids: plan
                .migrate_items
                .iter()
                .map(|m| m.item.id.clone())
                .collect(),
            inbox_ids: HashSet::new(),
            clean_duplicates: false,
        }
    }

    pub fn action_count(&self, plan: &OrganizePlan) -> usize {
        self.migrate_ids.len()
            + self.inbox_ids.len()
            + if self.clean_duplicates && !plan.duplicate_files.is_empty() {
                plan.duplicate_files.len()
            } else {
                0
            }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BackupFileEntry {
    pub app_name: String,
    pub original_path: PathBuf,
    pub backup_filename: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MigrationBackupManifest {
    pub created_at: String,
    pub entries: Vec<BackupFileEntry>,
    pub store_backup_filename: Option<String>,
}

#[derive(Debug, Clone)]
pub struct MigrationBackupSummary {
    pub dir: PathBuf,
    pub created_at: String,
    pub launcher_count: usize,
}

#[derive(Debug, Clone, Default)]
pub struct OrganizeExecutionSummary {
    pub migrated_count: usize,
    pub moved_count: usize,
    pub cleaned_duplicates: usize,
    pub freed_bytes: u64,
    pub backup_dir: Option<PathBuf>,
}

pub fn migration_backups_root() -> PathBuf {
    VeyraConfig::data_dir().join("migration-backups")
}

/// Inspects the current AppImage scan report (read-only) and groups actionable work into
/// 3 clean buckets:
/// 1. External AppManager / Gear Lever launchers ready for safe Veyra handover
/// 2. Genuinely new (non-duplicate) Inbox AppImages available to integrate into `~/Applications`
/// 3. Older duplicate copies that can optionally be cleaned to reclaim disk space
pub fn build_organize_plan(report: &ScanReport) -> OrganizePlan {
    let mut plan = OrganizePlan::default();

    // Build set of stale duplicate paths (everything except the newest/managed copy in each group)
    let mut stale_paths: HashSet<PathBuf> = HashSet::new();
    for grp in &report.duplicates {
        for stale in grp.items.iter().skip(1) {
            stale_paths.insert(stale.clone());
            let size_bytes = fs::metadata(stale).map(|m| m.len()).unwrap_or(0);
            let file_name = stale
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("AppImage")
                .to_string();
            plan.duplicate_reclaimable_bytes += size_bytes;
            plan.duplicate_files.push(DuplicateFileCandidate {
                family_name: grp.display_name.clone(),
                path: stale.clone(),
                file_name,
                size_bytes,
            });
        }
    }

    // Track families that already have a managed/integrated installation
    let mut managed_families: HashSet<String> = HashSet::new();
    for item in &report.items {
        if item.status != AppImageStatus::InboxUnorganized {
            managed_families.insert(item.family_key.clone());
        }
    }

    // Bucket 1: Detect external launchers (AppManager / Gear Lever / third-party) not yet managed by Veyra
    for item in &report.items {
        if is_appmanager_self(item) {
            plan.appmanager_present = true;
            continue;
        }
        let Some(desktop_path) = &item.desktop_file else {
            continue;
        };
        if veyra_core::config::managed_path(desktop_path) {
            continue;
        }
        let Ok(raw) = fs::read_to_string(desktop_path) else {
            continue;
        };
        if let Some(candidate) = detect_migration_candidate(item, desktop_path, &raw) {
            plan.migrate_items.push(candidate);
        }
    }

    // Bucket 2: Genuinely new inbox AppImages (keep only the newest per unintegrated family, never stale duplicates)
    let mut best_inbox_by_family: HashMap<String, &AppImageItem> = HashMap::new();
    for item in &report.items {
        if item.status != AppImageStatus::InboxUnorganized {
            continue;
        }
        if stale_paths.contains(&item.path) || managed_families.contains(&item.family_key) {
            continue;
        }
        best_inbox_by_family
            .entry(item.family_key.clone())
            .and_modify(|prev| {
                if item.modified_epoch > prev.modified_epoch {
                    *prev = item;
                }
            })
            .or_insert(item);
    }

    let home = dirs::home_dir();
    let mut inbox_items: Vec<InboxCandidate> = best_inbox_by_family
        .into_values()
        .map(|item| {
            let dir_label = item
                .path
                .parent()
                .map(|p| {
                    if let Some(h) = &home
                        && let Ok(rel) = p.strip_prefix(h)
                    {
                        format!("~/{}", rel.display())
                    } else {
                        p.display().to_string()
                    }
                })
                .unwrap_or_default();
            InboxCandidate {
                item: item.clone(),
                source_dir_label: dir_label,
            }
        })
        .collect();
    inbox_items.sort_by(|a, b| {
        a.item
            .display_name
            .to_lowercase()
            .cmp(&b.item.display_name.to_lowercase())
    });
    plan.inbox_items = inbox_items;

    plan
}

fn is_appmanager_self(item: &AppImageItem) -> bool {
    if item.display_name.eq_ignore_ascii_case("AppManager")
        || item.family_key.eq_ignore_ascii_case("appmanager")
    {
        return true;
    }
    item.desktop_file.as_ref().is_some_and(|p| {
        p.file_name()
            .and_then(|n| n.to_str())
            .is_some_and(|n| n.eq_ignore_ascii_case("com.github.AppManager.desktop"))
    })
}

pub fn detect_migration_candidate(
    item: &AppImageItem,
    desktop_path: &Path,
    raw_desktop: &str,
) -> Option<MigrationCandidate> {
    // Already managed by Veyra — nothing to migrate!
    if raw_desktop
        .lines()
        .any(|l| l.trim().eq_ignore_ascii_case("X-Managed-By=Veyra"))
    {
        return None;
    }

    // Never touch system-packaged AppImages living under /usr, /opt, /var, or /snap
    let p_str = item.path.to_string_lossy();
    if p_str.starts_with("/usr/")
        || p_str.starts_with("/opt/")
        || p_str.starts_with("/var/")
        || p_str.starts_with("/snap/")
    {
        return None;
    }

    let lower = raw_desktop.to_lowercase();
    let has_appmanager_ref =
        lower.contains("appmanager uninstall") || lower.contains("com.github.appmanager");
    let has_gearlever_ref = lower.contains("gearlever") || lower.contains("it.mijorus.gearlever");
    let has_ail_ref = lower.contains("appimagelauncher");

    let source_manager = if has_appmanager_ref {
        "AppManager"
    } else if has_gearlever_ref {
        "Gear Lever"
    } else if has_ail_ref {
        "AppImageLauncher"
    } else if item.status == AppImageStatus::Managed {
        // Desktop entry pointing into ~/Applications without X-Managed-By=Veyra
        "AppManager"
    } else {
        return None;
    };

    let parsed = crate::desktop::parse_desktop_str(raw_desktop);
    let exec_ov = parse_exec_launch_overrides(&parsed.exec);

    Some(MigrationCandidate {
        item: item.clone(),
        desktop_path: desktop_path.to_path_buf(),
        source_manager: source_manager.to_string(),
        imported_args: exec_ov.extra_args,
        imported_env: exec_ov.env_vars,
        imported_sandbox: exec_ov.sandbox,
        imported_extract_and_run: exec_ov.extract_and_run,
        imported_update_url: parsed.update_url,
        has_external_uninstall_action: has_appmanager_ref || has_gearlever_ref || has_ail_ref,
    })
}

/// Executes only the user-selected buckets from `OrganizePlan`, creating a full reversible backup
/// before modifying any `.desktop` file, and streaming human-readable progress lines via `on_log`.
pub fn execute_organize_plan<F>(
    config: &AppImageConfig,
    plan: &OrganizePlan,
    selection: &OrganizeSelection,
    mut on_log: F,
) -> Result<OrganizeExecutionSummary>
where
    F: FnMut(String),
{
    let mut mgr = AppImageManager::new(config.clone());
    let mut summary = OrganizeExecutionSummary::default();

    // 1. Migrate selected external launchers in place (with full reversible backup first!)
    let to_migrate: Vec<&MigrationCandidate> = plan
        .migrate_items
        .iter()
        .filter(|m| selection.migrate_ids.contains(&m.item.id))
        .collect();

    if !to_migrate.is_empty() {
        let backups_root = migration_backups_root();
        let store_path = AppImageStore::store_path();
        let backup_dir = migrate_launchers_with_backup(
            &mut mgr.store,
            &store_path,
            &backups_root,
            &to_migrate,
            &mut on_log,
        )?;
        summary.migrated_count = to_migrate.len();
        summary.backup_dir = Some(backup_dir);
    }

    // 2. Move & integrate selected Inbox AppImages into Veyra's managed directory
    let to_move: Vec<&InboxCandidate> = plan
        .inbox_items
        .iter()
        .filter(|i| selection.inbox_ids.contains(&i.item.id))
        .collect();

    for cand in to_move {
        on_log(format!(
            "Integrating {} into {}…",
            cand.item.display_name, config.managed_dir
        ));
        match mgr.integrate(&cand.item) {
            Ok(dest) => {
                summary.moved_count += 1;
                on_log(format!(
                    "  ✓ {} → {}",
                    cand.item.display_name,
                    dest.display()
                ));
            }
            Err(e) => {
                on_log(format!(
                    "  ✗ Failed to integrate {}: {e}",
                    cand.item.display_name
                ));
            }
        }
    }

    // 3. Optionally clean older duplicate copies
    if selection.clean_duplicates && !plan.duplicate_files.is_empty() {
        on_log(format!(
            "Cleaning {} older duplicate AppImage file(s)…",
            plan.duplicate_files.len()
        ));
        for dup in &plan.duplicate_files {
            if dup.path.exists() {
                match fs::remove_file(&dup.path) {
                    Ok(()) => {
                        summary.cleaned_duplicates += 1;
                        summary.freed_bytes += dup.size_bytes;
                        on_log(format!(
                            "  ✓ Removed {} ({})",
                            dup.file_name,
                            format_bytes(dup.size_bytes)
                        ));
                    }
                    Err(e) => {
                        on_log(format!("  ✗ Could not remove {}: {e}", dup.file_name));
                    }
                }
            }
        }
    }

    refresh_desktop_database();
    on_log(format!(
        "Done — {} migrated, {} integrated, {} duplicate(s) cleaned ({} freed).",
        summary.migrated_count,
        summary.moved_count,
        summary.cleaned_duplicates,
        format_bytes(summary.freed_bytes)
    ));

    Ok(summary)
}

pub fn migrate_launchers_with_backup<F>(
    store: &mut AppImageStore,
    store_path: &Path,
    backups_root: &Path,
    candidates: &[&MigrationCandidate],
    on_log: &mut F,
) -> Result<PathBuf>
where
    F: FnMut(String),
{
    ensure_unmanaged(store_path)?;
    ensure_unmanaged(backups_root)?;
    for cand in candidates {
        ensure_unmanaged(&cand.desktop_path)?;
    }
    let stamp = chrono::Local::now().format("%Y%m%d-%H%M%S").to_string();
    let created_at = chrono::Local::now().format("%Y-%m-%d %H:%M:%S").to_string();
    let backup_dir = backups_root.join(&stamp);
    fs::create_dir_all(backups_root)?;
    fs::create_dir(&backup_dir)
        .with_context(|| format!("creating backup dir {}", backup_dir.display()))?;

    let mut manifest = MigrationBackupManifest {
        created_at,
        entries: Vec::new(),
        store_backup_filename: None,
    };

    // Backup existing AppImage override store before updating it
    if store_path.is_file() {
        let store_bak = "appimages.json.bak".to_string();
        fs::copy(store_path, backup_dir.join(&store_bak))?;
        manifest.store_backup_filename = Some(store_bak);
    }

    on_log(format!(
        "Created reversible backup at {}",
        backup_dir.display()
    ));

    for (idx, cand) in candidates.iter().enumerate() {
        let orig_fname = cand
            .desktop_path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("launcher.desktop");
        let backup_filename = format!("{idx:02}-{orig_fname}");

        // 1. Copy original desktop file byte-for-byte before touching it
        fs::copy(&cand.desktop_path, backup_dir.join(&backup_filename)).with_context(|| {
            format!("backing up {}", cand.desktop_path.display())
        })?;
        manifest.entries.push(BackupFileEntry {
            app_name: cand.item.display_name.clone(),
            original_path: cand.desktop_path.clone(),
            backup_filename,
        });

        // 2. Merge imported flags, env vars, sandbox, and update URL into Veyra's store
        let mut ov = store.get(&cand.item.id);
        if ov.extra_args.is_empty() && !cand.imported_args.is_empty() {
            ov.extra_args = cand.imported_args.clone();
        }
        if ov.env_vars.is_empty() && !cand.imported_env.is_empty() {
            ov.env_vars = cand.imported_env.clone();
        }
        if !ov.extract_and_run && cand.imported_extract_and_run {
            ov.extract_and_run = true;
        }
        if ov.sandbox == SandboxMode::None && cand.imported_sandbox != SandboxMode::None {
            ov.sandbox = cand.imported_sandbox;
        }
        if ov.custom_update_source.is_none() && cand.imported_update_url.is_some() {
            ov.custom_update_source = cand.imported_update_url.clone();
        }
        store.upsert(cand.item.id.clone(), ov.clone());

        // 3. Rewrite the `.desktop` file IN PLACE under Veyra ownership (keeping icon, WMClass, MIME types, pins!)
        let existing_desktop = parse_desktop_file(&cand.desktop_path).ok();
        let name = ov
            .custom_name
            .as_deref()
            .filter(|s| !s.is_empty())
            .or_else(|| {
                existing_desktop
                    .as_ref()
                    .map(|d| d.name.as_str())
                    .filter(|s| !s.is_empty())
            })
            .unwrap_or(&cand.item.display_name);
        let icon_val = existing_desktop
            .as_ref()
            .and_then(|d| d.icon.as_deref())
            .or(cand.item.icon_path.as_deref());
        let update_url = ov
            .custom_update_source
            .as_deref()
            .or(cand.item.desktop_update_url.as_deref());

        let rewritten = generate_desktop_file(
            name,
            &cand.item.path,
            icon_val,
            existing_desktop.as_ref(),
            &ov,
            cand.item.version.as_deref(),
            update_url,
        );
        fs::write(&cand.desktop_path, rewritten).with_context(|| {
            format!("rewriting migrated launcher {}", cand.desktop_path.display())
        })?;

        let badges = cand.summary_badges();
        let extra = if badges.is_empty() {
            String::new()
        } else {
            format!(" (preserved: {})", badges.join(", "))
        };
        on_log(format!(
            "  ✓ Migrated {} from {}{}",
            cand.item.display_name, cand.source_manager, extra
        ));
    }

    store.save_to_path(store_path)?;
    let manifest_body = serde_json::to_string_pretty(&manifest)?;
    fs::write(backup_dir.join("manifest.json"), manifest_body)?;

    Ok(backup_dir)
}

pub fn latest_migration_backup() -> Option<MigrationBackupSummary> {
    latest_migration_backup_in(&migration_backups_root())
}

pub fn latest_migration_backup_in(root: &Path) -> Option<MigrationBackupSummary> {
    let mut dirs: Vec<PathBuf> = fs::read_dir(root)
        .ok()?
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_dir() && p.join("manifest.json").is_file())
        .collect();
    dirs.sort();
    let newest = dirs.pop()?;
    let raw = fs::read_to_string(newest.join("manifest.json")).ok()?;
    let manifest: MigrationBackupManifest = serde_json::from_str(&raw).ok()?;
    Some(MigrationBackupSummary {
        dir: newest,
        created_at: manifest.created_at,
        launcher_count: manifest.entries.len(),
    })
}

pub fn restore_latest_migration_backup() -> Result<String> {
    let Some(summary) = latest_migration_backup() else {
        bail!("No migration backup found to restore");
    };
    let count = restore_backup_from_dir(&summary.dir, &AppImageStore::store_path())?;
    refresh_desktop_database();
    Ok(format!(
        "Restored {count} original desktop shortcut(s) from {}",
        summary.created_at
    ))
}

pub fn restore_backup_from_dir(backup_dir: &Path, store_path: &Path) -> Result<usize> {
    let manifest_path = backup_dir.join("manifest.json");
    let raw = fs::read_to_string(&manifest_path)
        .with_context(|| format!("reading {}", manifest_path.display()))?;
    let manifest: MigrationBackupManifest = serde_json::from_str(&raw)?;

    ensure_unmanaged(backup_dir)?;
    if manifest.store_backup_filename.is_some() {
        ensure_unmanaged(store_path)?;
    }
    for entry in &manifest.entries {
        ensure_unmanaged(&entry.original_path)?;
    }
    let mut restored = 0usize;
    for entry in &manifest.entries {
        let src = backup_dir.join(&entry.backup_filename);
        if src.is_file() {
            if let Some(parent) = entry.original_path.parent() {
                fs::create_dir_all(parent)?;
            }
            fs::copy(&src, &entry.original_path).with_context(|| {
                format!("restoring {}", entry.original_path.display())
            })?;
            restored += 1;
        }
    }

    if let Some(store_bak) = &manifest.store_backup_filename {
        let src = backup_dir.join(store_bak);
        if src.is_file() {
            if let Some(parent) = store_path.parent() {
                fs::create_dir_all(parent)?;
            }
            fs::copy(&src, store_path)?;
        }
    }

    let _ = fs::remove_dir_all(backup_dir);
    Ok(restored)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::elf::AppImageKind;
    use crate::scanner::DuplicateGroup;
    use crate::store::AppImageOverride;

    fn dummy_item(
        id: &str,
        family: &str,
        name: &str,
        path: PathBuf,
        status: AppImageStatus,
        desktop_file: Option<PathBuf>,
        modified_epoch: i64,
    ) -> AppImageItem {
        AppImageItem {
            id: id.into(),
            family_key: family.into(),
            display_name: name.into(),
            path,
            size_bytes: 1024 * 1024,
            modified_epoch,
            kind: AppImageKind::Type2Elf,
            arch: "x86_64".into(),
            version: Some("1.0.0".into()),
            comment: None,
            categories: vec!["Utility".into()],
            icon_path: Some(family.into()),
            resolved_icon: None,
            desktop_file,
            status,
            squashfs_offset: None,
            embedded_update_info: None,
            desktop_update_url: None,
            overrides: AppImageOverride::default(),
        }
    }

    #[test]
    fn parses_exec_flags_env_sandbox_and_extract_and_run() {
        let parsed = parse_exec_launch_overrides(
            r#"env ELECTRON_OZONE_PLATFORM_HINT=auto "/home/v3/Applications/veditor" --appimage-extract-and-run --no-sandbox %U"#,
        );
        assert_eq!(
            parsed.env_vars,
            vec![("ELECTRON_OZONE_PLATFORM_HINT".into(), "auto".into())]
        );
        assert!(parsed.extract_and_run);
        assert_eq!(parsed.extra_args, vec!["--no-sandbox".to_string()]);
        assert_eq!(parsed.sandbox, SandboxMode::None);
    }

    #[test]
    fn detects_appmanager_and_skips_veyra_managed_launchers() {
        let item = dummy_item(
            "veditor",
            "veditor",
            "veditor",
            PathBuf::from("/home/v3/Applications/veditor"),
            AppImageStatus::Managed,
            Some(PathBuf::from("/tmp/veditor.desktop")),
            100,
        );

        let appmanager_desktop = r#"[Desktop Entry]
Name=veditor
Exec="/home/v3/Applications/veditor" --no-sandbox %U
Icon=veditor
X-AppImage-UpdateURL=https://github.com/v3ndettaaa/veditor
Actions=Uninstall;

[Desktop Action Uninstall]
Name=Move to Trash
Exec=/home/v3/Applications/AppManager uninstall "/home/v3/Applications/veditor"
"#;
        let cand =
            detect_migration_candidate(&item, Path::new("/tmp/veditor.desktop"), appmanager_desktop)
                .expect("should detect AppManager desktop entry");
        assert_eq!(cand.source_manager, "AppManager");
        assert_eq!(cand.imported_args, vec!["--no-sandbox".to_string()]);
        assert_eq!(
            cand.imported_update_url.as_deref(),
            Some("https://github.com/v3ndettaaa/veditor")
        );
        assert!(cand.has_external_uninstall_action);

        let veyra_desktop = "[Desktop Entry]\nName=veditor\nX-Managed-By=Veyra\n";
        assert!(
            detect_migration_candidate(&item, Path::new("/tmp/veditor.desktop"), veyra_desktop)
                .is_none()
        );

        // System-owned AppImages in /opt or /usr/local must never be touched by migration
        let sys_item = dummy_item(
            "simpmusic",
            "simpmusic",
            "SimpMusic",
            PathBuf::from("/opt/simpmusic-bin/simpmusic-bin.AppImage"),
            AppImageStatus::IntegratedExternal,
            Some(PathBuf::from("/tmp/simpmusic.desktop")),
            100,
        );
        assert!(
            detect_migration_candidate(
                &sys_item,
                Path::new("/tmp/simpmusic.desktop"),
                "[Desktop Entry]\nName=SimpMusic\nExec=/opt/simpmusic-bin/simpmusic-bin.AppImage %u\n"
            )
            .is_none()
        );
    }

    #[test]
    fn organize_plan_separates_new_inbox_from_duplicates() {
        let tmp = tempfile::tempdir().unwrap();
        let managed = tmp.path().join("veditor");
        let old_dup = tmp.path().join("veditor_3.2.0.AppImage");
        let new_app_old = tmp.path().join("opencode_1.0.AppImage");
        let new_app_new = tmp.path().join("opencode_2.0.AppImage");
        for f in [&managed, &old_dup, &new_app_old, &new_app_new] {
            fs::write(f, b"dummy").unwrap();
        }

        let report = ScanReport {
            items: vec![
                dummy_item(
                    "veditor-managed",
                    "veditor",
                    "veditor",
                    managed.clone(),
                    AppImageStatus::Managed,
                    None,
                    300,
                ),
                dummy_item(
                    "veditor-old",
                    "veditor",
                    "veditor",
                    old_dup.clone(),
                    AppImageStatus::InboxUnorganized,
                    None,
                    100,
                ),
                dummy_item(
                    "opencode-old",
                    "opencode",
                    "OpenCode",
                    new_app_old.clone(),
                    AppImageStatus::InboxUnorganized,
                    None,
                    100,
                ),
                dummy_item(
                    "opencode-new",
                    "opencode",
                    "OpenCode",
                    new_app_new.clone(),
                    AppImageStatus::InboxUnorganized,
                    None,
                    200,
                ),
            ],
            managed_count: 1,
            inbox_count: 3,
            total_bytes: 20,
            duplicates: vec![
                DuplicateGroup {
                    family_key: "veditor".into(),
                    display_name: "veditor".into(),
                    items: vec![managed, old_dup.clone()],
                    reclaimable_bytes: 5,
                },
                DuplicateGroup {
                    family_key: "opencode".into(),
                    display_name: "OpenCode".into(),
                    items: vec![new_app_new.clone(), new_app_old.clone()],
                    reclaimable_bytes: 5,
                },
            ],
        };

        let plan = build_organize_plan(&report);
        assert_eq!(plan.inbox_items.len(), 1);
        assert_eq!(plan.inbox_items[0].item.path, new_app_new);
        assert_eq!(plan.duplicate_files.len(), 2);
    }

    #[test]
    fn migration_backup_and_restore_round_trip() {
        let tmp = tempfile::tempdir().unwrap();
        let desktop_path = tmp.path().join("veditor.desktop");
        let original = r#"[Desktop Entry]
Name=veditor
Exec="/home/v3/Applications/veditor" --no-sandbox %U
Type=Application
Icon=veditor
StartupWMClass=veditor
X-AppImage-Version=11.1.0
X-AppImage-UpdateURL=https://github.com/v3ndettaaa/veditor
Actions=Uninstall;

[Desktop Action Uninstall]
Name=Move to Trash
Exec=/home/v3/Applications/AppManager uninstall "/home/v3/Applications/veditor"
"#;
        fs::write(&desktop_path, original).unwrap();

        let item = dummy_item(
            "veditor-id",
            "veditor",
            "veditor",
            PathBuf::from("/home/v3/Applications/veditor"),
            AppImageStatus::Managed,
            Some(desktop_path.clone()),
            100,
        );
        let cand = detect_migration_candidate(&item, &desktop_path, original).unwrap();
        let mut store = AppImageStore::default();
        let store_path = tmp.path().join("appimages.json");
        let backups_root = tmp.path().join("migration-backups");
        let mut logs = Vec::new();

        let bak_dir = migrate_launchers_with_backup(
            &mut store,
            &store_path,
            &backups_root,
            &[&cand],
            &mut |l| logs.push(l),
        )
        .unwrap();

        // Verify rewritten desktop file is cleanly Veyra-owned and preserves flags & update URL
        let migrated_text = fs::read_to_string(&desktop_path).unwrap();
        assert!(migrated_text.contains("X-Managed-By=Veyra"));
        assert!(migrated_text.contains("--no-sandbox"));
        assert!(migrated_text.contains("X-AppImage-UpdateURL=https://github.com/v3ndettaaa/veditor"));
        assert!(!migrated_text.contains("AppManager uninstall"));

        let saved_store = AppImageStore::load_from_path(&store_path).unwrap();
        let saved_ov = saved_store.get("veditor-id");
        assert_eq!(saved_ov.extra_args, vec!["--no-sandbox".to_string()]);
        assert_eq!(
            saved_ov.custom_update_source.as_deref(),
            Some("https://github.com/v3ndettaaa/veditor")
        );

        // Verify latest backup discovery & byte-for-byte restore!
        let found = latest_migration_backup_in(&backups_root).unwrap();
        assert_eq!(found.launcher_count, 1);
        // A dotfile manager may take ownership between migration and restore.
        let external = tmp.path().join("linked.desktop");
        fs::rename(&desktop_path, &external).unwrap();
        std::os::unix::fs::symlink(&external, &desktop_path).unwrap();
        assert!(restore_backup_from_dir(&bak_dir, &store_path).is_err());
        assert_eq!(fs::read_to_string(&external).unwrap(), migrated_text);
        assert!(bak_dir.exists());
        fs::remove_file(&desktop_path).unwrap();
        fs::rename(&external, &desktop_path).unwrap();
        let restored_count = restore_backup_from_dir(&bak_dir, &store_path).unwrap();
        assert_eq!(restored_count, 1);
        assert_eq!(fs::read_to_string(&desktop_path).unwrap(), original);
        assert!(latest_migration_backup_in(&backups_root).is_none());
    }
}
