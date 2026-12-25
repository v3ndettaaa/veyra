pub mod desktop;
pub mod elf;
pub mod scanner;
pub mod store;
pub mod zsync;

pub use desktop::{
    DesktopEntry, extract_cached_preview_icon, generate_desktop_file, parse_desktop_file,
};
pub use elf::{AppImageKind, AppImageProbe, UpdateInfo, probe_appimage};
pub use scanner::{
    AppImageItem, AppImageManager, AppImageStatus, DuplicateGroup, ScanReport,
};
pub use store::{AppImageOverride, AppImageStore, SandboxMode};
pub use zsync::{
    DeltaPlan, DeltaStats, UpdateAvailability, UpdateMethod, ZsyncControl, apply_update,
    check_for_update,
};
