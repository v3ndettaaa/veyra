pub mod model;
pub mod providers;
pub mod store;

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
