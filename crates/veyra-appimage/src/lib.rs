pub mod desktop;
pub mod elf;
pub mod organize;
pub mod scanner;
pub mod store;
pub mod zsync;

pub use desktop::{
    DesktopEntry, ParsedExecOverrides, extract_cached_preview_icon, generate_desktop_file,
    parse_desktop_file, parse_exec_launch_overrides,
};
pub use elf::{AppImageKind, AppImageProbe, UpdateInfo, probe_appimage};
pub use organize::{
    DuplicateFileCandidate, InboxCandidate, MigrationBackupSummary, MigrationCandidate,
    OrganizeExecutionSummary, OrganizePlan, OrganizeSelection, build_organize_plan,
    execute_organize_plan, latest_migration_backup, restore_latest_migration_backup,
};
pub use scanner::{
    AppImageItem, AppImageManager, AppImageStatus, DuplicateGroup, ScanReport,
};
pub use store::{AppImageOverride, AppImageStore, SandboxMode};
pub use zsync::{
    DeltaPlan, DeltaStats, UpdateAvailability, UpdateMethod, ZsyncControl, apply_update,
    check_for_update,
};
