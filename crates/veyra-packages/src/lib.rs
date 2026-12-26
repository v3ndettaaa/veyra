pub mod flatpak;
pub mod model;
pub mod providers;
pub mod store;
pub mod updater;

pub use flatpak::{
    FlatpakPermGroup, FlatpakPermKey, FlatpakPermState, FlatpakPermissionsReport,
    load_flatpak_permissions, reset_flatpak_overrides, set_flatpak_permission,
};
pub use model::{
    InstalledPackage, PackageInventory, PackageSource, PendingUpdate, UpgradeAction,
};
pub use providers::{
    build_remove_action, build_upgrade_action, check_all_updates, inspect_flatpak_permissions,
    list_arch_orphans, load_package_inventory,
};
pub use store::{
    StoreApp, StoreCategory, StoreSourceFilter, build_install_action, cache_store_icon,
    fetch_store_browse, inspect_store_app, search_store,
};
pub use updater::{
    SelfUpdateTarget, VeyraReleaseInfo, VeyraUpdateStatus, check_veyra_release,
    detect_self_update_target, download_and_install_veyra_update, is_newer_version,
};
