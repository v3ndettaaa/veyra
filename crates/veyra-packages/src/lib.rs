pub mod model;
pub mod providers;

pub use model::{
    InstalledPackage, PackageInventory, PackageSource, PendingUpdate, UpgradeAction,
};
pub use providers::{
    build_remove_action, build_upgrade_action, check_all_updates, inspect_flatpak_permissions,
    list_arch_orphans, load_package_inventory,
};
