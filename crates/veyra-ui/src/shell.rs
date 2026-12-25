use crate::state::*;
use crate::views;
use crate::widgets::{keycap, pill, section_eyebrow};
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::{Icon, IconName, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use smol::Timer;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use veyra_appimage::{
    AppImageItem, AppImageManager, SandboxMode, ScanReport, UpdateAvailability, apply_update,
    check_for_update,
};
use veyra_core::{
    AccentPreset, DistroInfo, SystemCapabilities, ThemePreference, UiDensity, VeyraConfig,
    format_bytes, run_streaming, spawn_detached,
};
use veyra_packages::{
    InstalledPackage, PackageInventory, PackageSource, PendingUpdate, UpgradeAction,
    check_all_updates, inspect_flatpak_permissions, list_arch_orphans, load_package_inventory,
};
use veyra_system::{
    AutostartEntry, BluetoothSnapshot, CleanupTarget, DevicesSnapshot, NetworkSnapshot,
    PowerProfile, ServiceScope, SystemSnapshot, SystemTelemetry, SystemdUnit, bluetooth_connect,
    bluetooth_disconnect, bluetooth_set_power, control_unit, execute_cleanup, fetch_unit_logs,
    kill_process, list_autostart, list_systemd_units, load_bluetooth_snapshot,
    load_devices_snapshot, load_network_snapshot, scan_cleanup_targets, set_brightness_percent,
    set_default_audio_sink, set_power_profile, set_volume_percent, terminate_process,
    toggle_autostart, toggle_mic_mute, toggle_volume_mute, wifi_connect, wifi_set_enabled,
};
use veyra_theme::{SystemFonts, VeyraPalette, apply_theme, discover_system_fonts};

pub struct VeyraShell {
    pub config: VeyraConfig,
    pub distro: DistroInfo,
    pub capabilities: SystemCapabilities,
    pub system_fonts: SystemFonts,
    pub resolved_ui_font: String,
    pub resolved_mono_font: String,
    pub palette: VeyraPalette,

    pub active_section: NavSection,
    pub status_message: String,

    // Live telemetry
    pub telemetry_snapshot: SystemSnapshot,
    pub history: TelemetryHistory,
    pub proc_sort: ProcessSort,

    // AppImage Hub
    pub appimage_report: ScanReport,
    pub appimage_filter: AppImageFilter,
    pub selected_appimage_id: Option<String>,
    pub appimage_updates: HashMap<String, UpdateAvailability>,

    // Packages & Updates
    pub packages: PackageInventory,
    pub packages_loading: bool,
    pub pkg_filter_mode: PackageFilterMode,
    pub pkg_source_filter: Option<PackageSource>,
    pub selected_pkg_id: Option<String>,
    pub selected_flatpak_perms: Vec<String>,
    pub pending_updates: Vec<PendingUpdate>,
    pub checking_updates: bool,
    pub arch_orphans: Vec<String>,

    // Services & Startup
    pub service_tab: ServiceTab,
    pub service_filter: ServiceFilter,
    pub system_units: Vec<SystemdUnit>,
    pub user_units: Vec<SystemdUnit>,
    pub autostart_entries: Vec<AutostartEntry>,
    pub selected_unit_name: Option<String>,
    pub selected_unit_logs: Vec<String>,

    // Connectivity, Devices, Storage
    pub network: NetworkSnapshot,
    pub bluetooth: BluetoothSnapshot,
    pub devices: DevicesSnapshot,
    pub cleanup_targets: Vec<CleanupTarget>,

    // Command Palette (Ctrl+K) & Live Streaming Drawer
    pub command_palette_open: bool,
    pub command_drawer: CommandDrawerState,

    // Input entities
    pub palette_input: Entity<InputState>,
    pub appimage_search: Entity<InputState>,
    pub ai_update_url_input: Entity<InputState>,
    pub ai_args_input: Entity<InputState>,
    pub ai_env_input: Entity<InputState>,
    pub pkg_search: Entity<InputState>,
    pub proc_search: Entity<InputState>,
    pub service_search: Entity<InputState>,
    pub font_search: Entity<InputState>,

    pub focus_handle: FocusHandle,
    _subscriptions: Vec<Subscription>,
}

impl VeyraShell {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let config = VeyraConfig::load_or_default();
        let distro = DistroInfo::detect();
        let capabilities = SystemCapabilities::probe();
        let system_fonts = discover_system_fonts();
        let resolved_ui_font = system_fonts.resolve_ui_font(&config.appearance.ui_font);
        let resolved_mono_font = system_fonts.resolve_mono_font(&config.appearance.mono_font);
        let palette = apply_theme(
            &config.appearance,
            &resolved_ui_font,
            &resolved_mono_font,
            Some(window),
            cx,
        );

        let palette_input = cx.new(|cx| {
            InputState::new(window, cx).placeholder("Type a command, section, or AppImage name…")
        });
        let appimage_search = cx.new(|cx| InputState::new(window, cx).placeholder("Filter AppImages…"));
        let ai_update_url_input = cx.new(|cx| {
            InputState::new(window, cx).placeholder("https://github.com/owner/repo or .zsync URL")
        });
        let ai_args_input = cx.new(|cx| {
            InputState::new(window, cx).placeholder("--ozone-platform=wayland --no-sandbox")
        });
        let ai_env_input = cx.new(|cx| {
            InputState::new(window, cx).placeholder("ELECTRON_OZONE_PLATFORM_HINT=auto")
        });
        let pkg_search = cx.new(|cx| InputState::new(window, cx).placeholder("Search packages…"));
        let proc_search = cx.new(|cx| InputState::new(window, cx).placeholder("Filter processes…"));
        let service_search = cx.new(|cx| InputState::new(window, cx).placeholder("Filter units…"));
        let font_search = cx.new(|cx| InputState::new(window, cx).placeholder("Search system fonts…"));

        let mut subs = Vec::new();
        for inp in [
            &palette_input,
            &appimage_search,
            &pkg_search,
            &proc_search,
            &service_search,
            &font_search,
        ] {
            subs.push(cx.subscribe_in(inp, window, |this, _, ev: &InputEvent, _, cx| {
                if matches!(ev, InputEvent::Change) {
                    cx.notify();
                }
                let _ = this;
            }));
        }

        let focus_handle = cx.focus_handle();

        let mut shell = Self {
            config,
            distro,
            capabilities,
            system_fonts,
            resolved_ui_font,
            resolved_mono_font,
            palette,
            active_section: NavSection::Overview,
            status_message: "Loading system inventory…".to_string(),
            telemetry_snapshot: SystemSnapshot::default(),
            history: TelemetryHistory::default(),
            proc_sort: ProcessSort::Cpu,
            appimage_report: ScanReport::default(),
            appimage_filter: AppImageFilter::All,
            selected_appimage_id: None,
            appimage_updates: HashMap::new(),
            packages: PackageInventory::default(),
            packages_loading: true,
            pkg_filter_mode: PackageFilterMode::GuiApps,
            pkg_source_filter: None,
            selected_pkg_id: None,
            selected_flatpak_perms: Vec::new(),
            pending_updates: Vec::new(),
            checking_updates: false,
            arch_orphans: Vec::new(),
            service_tab: ServiceTab::System,
            service_filter: ServiceFilter::All,
            system_units: Vec::new(),
            user_units: Vec::new(),
            autostart_entries: Vec::new(),
            selected_unit_name: None,
            selected_unit_logs: Vec::new(),
            network: NetworkSnapshot::default(),
            bluetooth: BluetoothSnapshot::default(),
            devices: DevicesSnapshot::default(),
            cleanup_targets: Vec::new(),
            command_palette_open: false,
            command_drawer: CommandDrawerState::default(),
            palette_input,
            appimage_search,
            ai_update_url_input,
            ai_args_input,
            ai_env_input,
            pkg_search,
            proc_search,
            service_search,
            font_search,
            focus_handle,
            _subscriptions: subs,
        };

        shell.start_telemetry_loop(cx);
        shell.rescan_appimages(cx);
        shell.reload_packages(cx);
        shell.reload_connectivity(cx);
        shell.reload_devices(cx);
        shell.reload_services(cx);
        shell.reload_cleaner(cx);
        if shell.config.general.auto_check_updates {
            shell.trigger_check_updates(cx);
        }

        shell
    }

    fn start_telemetry_loop(&mut self, cx: &mut Context<Self>) {
        let interval_ms = self.config.general.refresh_interval_ms;
        let telemetry = Arc::new(Mutex::new(SystemTelemetry::new()));

        cx.spawn(async move |this, cx| {
            loop {
                let tel = telemetry.clone();
                let snapshot = cx
                    .background_executor()
                    .spawn(async move {
                        let mut guard = tel.lock().unwrap_or_else(|e| e.into_inner());
                        guard.sample()
                    })
                    .await;

                let ok = this.update(cx, |shell, cx| {
                    shell.history.push(
                        snapshot.cpu_usage,
                        snapshot.memory_percent(),
                        snapshot.net_rx_bytes_per_sec,
                    );
                    shell.telemetry_snapshot = snapshot;
                    cx.notify();
                });
                if ok.is_err() {
                    break;
                }
                Timer::after(Duration::from_millis(interval_ms)).await;
            }
        })
        .detach();
    }

    pub fn navigate(&mut self, section: NavSection, cx: &mut Context<Self>) {
        self.active_section = section;
        self.command_palette_open = false;
        cx.notify();
    }

    pub fn toggle_command_palette(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.command_palette_open = !self.command_palette_open;
        if self.command_palette_open {
            self.palette_input.update(cx, |inp, cx| {
                inp.set_value("", window, cx);
                inp.focus(window, cx);
            });
        }
        cx.notify();
    }

    pub fn close_overlay(&mut self, cx: &mut Context<Self>) {
        if self.command_palette_open {
            self.command_palette_open = false;
            cx.notify();
        } else if self.command_drawer.open && !self.command_drawer.running {
            self.command_drawer.open = false;
            cx.notify();
        }
    }

    pub fn refresh_active(&mut self, cx: &mut Context<Self>) {
        match self.active_section {
            NavSection::Overview => {
                self.rescan_appimages(cx);
                self.reload_connectivity(cx);
                self.reload_devices(cx);
            }
            NavSection::AppImages => self.rescan_appimages(cx),
            NavSection::Applications => self.reload_packages(cx),
            NavSection::Updates => self.trigger_check_updates(cx),
            NavSection::Services => self.reload_services(cx),
            NavSection::Connectivity => self.reload_connectivity(cx),
            NavSection::DevicesPower => self.reload_devices(cx),
            NavSection::StorageCleaner => self.reload_cleaner(cx),
            NavSection::Monitor | NavSection::Settings => {}
        }
    }

    // ---------- Theme & Font Live Controls ----------

    fn reapply_appearance(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.resolved_ui_font = self
            .system_fonts
            .resolve_ui_font(&self.config.appearance.ui_font);
        self.resolved_mono_font = self
            .system_fonts
            .resolve_mono_font(&self.config.appearance.mono_font);
        self.palette = apply_theme(
            &self.config.appearance,
            &self.resolved_ui_font,
            &self.resolved_mono_font,
            Some(window),
            cx,
        );
        let _ = self.config.save();
        cx.refresh_windows();
        cx.notify();
    }

    pub fn toggle_dark_light(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.config.appearance.theme = if self.palette.is_dark {
            ThemePreference::Light
        } else {
            ThemePreference::Dark
        };
        self.status_message = format!("Switched to {}", self.config.appearance.theme.label());
        self.reapply_appearance(window, cx);
    }

    pub fn set_theme_preference(
        &mut self,
        pref: ThemePreference,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.config.appearance.theme = pref;
        self.status_message = format!("Theme: {}", pref.label());
        self.reapply_appearance(window, cx);
    }

    pub fn set_accent(&mut self, acc: AccentPreset, window: &mut Window, cx: &mut Context<Self>) {
        self.config.appearance.accent = acc;
        self.reapply_appearance(window, cx);
    }

    pub fn set_density(&mut self, dens: UiDensity, cx: &mut Context<Self>) {
        self.config.appearance.density = dens;
        let _ = self.config.save();
        cx.notify();
    }

    pub fn set_translucent(&mut self, enabled: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.config.appearance.translucent = enabled;
        self.reapply_appearance(window, cx);
    }

    pub fn set_opacity(&mut self, opacity: f32, window: &mut Window, cx: &mut Context<Self>) {
        self.config.appearance.opacity = opacity;
        self.reapply_appearance(window, cx);
    }

    pub fn set_font_size(&mut self, size: f32, window: &mut Window, cx: &mut Context<Self>) {
        self.config.appearance.font_size = size;
        self.reapply_appearance(window, cx);
    }

    pub fn set_ui_font(&mut self, font: String, window: &mut Window, cx: &mut Context<Self>) {
        self.config.appearance.ui_font = font.clone();
        self.status_message = format!("UI font set to {font}");
        self.reapply_appearance(window, cx);
    }

    pub fn set_mono_font(&mut self, font: String, window: &mut Window, cx: &mut Context<Self>) {
        self.config.appearance.mono_font = font.clone();
        self.status_message = format!("Monospace font set to {font}");
        self.reapply_appearance(window, cx);
    }

    // ---------- AppImage Hub Actions ----------

    pub fn rescan_appimages(&mut self, cx: &mut Context<Self>) {
        let cfg = self.config.appimages.clone();
        cx.spawn(async move |this, cx| {
            let report = cx
                .background_executor()
                .spawn(async move { AppImageManager::new(cfg).scan() })
                .await;
            let _ = this.update(cx, |shell, cx| {
                let total = report.items.len();
                let inbox = report.inbox_count;
                shell.appimage_report = report;
                if shell.selected_appimage_id.is_none()
                    && let Some(first) = shell.appimage_report.items.first()
                {
                    shell.selected_appimage_id = Some(first.id.clone());
                }
                shell.status_message = format!("Indexed {total} AppImage(s) ({inbox} in Inbox)");
                cx.notify();
            });
        })
        .detach();
    }

    pub fn select_appimage(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.selected_appimage_id = Some(id.to_string());
        if let Some(item) = self.appimage_report.items.iter().find(|i| i.id == id).cloned() {
            let url = item
                .overrides
                .custom_update_source
                .clone()
                .or(item.desktop_update_url.clone())
                .unwrap_or_default();
            let args = item.overrides.extra_args.join(" ");
            let env_str = item
                .overrides
                .env_vars
                .iter()
                .map(|(k, v)| format!("{k}={v}"))
                .collect::<Vec<_>>()
                .join(" ");

            self.ai_update_url_input
                .update(cx, |inp, cx| inp.set_value(url, window, cx));
            self.ai_args_input
                .update(cx, |inp, cx| inp.set_value(args, window, cx));
            self.ai_env_input
                .update(cx, |inp, cx| inp.set_value(env_str, window, cx));
        }
        cx.notify();
    }

    pub fn launch_appimage(&mut self, item: &AppImageItem, cx: &mut Context<Self>) {
        let mgr = AppImageManager::new(self.config.appimages.clone());
        match mgr.launch(item) {
            Ok(()) => self.status_message = format!("Launched {}", item.display_name),
            Err(err) => self.status_message = format!("Launch failed: {err}"),
        }
        cx.notify();
    }

    pub fn integrate_appimage(&mut self, item: AppImageItem, cx: &mut Context<Self>) {
        let cfg = self.config.appimages.clone();
        let name = item.display_name.clone();
        self.status_message = format!("Integrating {name} into desktop menu…");
        cx.notify();

        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move { AppImageManager::new(cfg).integrate(&item) })
                .await;
            let _ = this.update(cx, |shell, cx| {
                match res {
                    Ok(dest) => {
                        shell.status_message =
                            format!("Integrated {name} → {}", dest.display());
                        shell.rescan_appimages(cx);
                    }
                    Err(e) => shell.status_message = format!("Integration failed: {e}"),
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn uninstall_appimage(&mut self, item: AppImageItem, cx: &mut Context<Self>) {
        let cfg = self.config.appimages.clone();
        let name = item.display_name.clone();
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move { AppImageManager::new(cfg).uninstall(&item) })
                .await;
            let _ = this.update(cx, |shell, cx| {
                match res {
                    Ok(()) => {
                        shell.selected_appimage_id = None;
                        shell.status_message = format!("Uninstalled {name} cleanly.");
                        shell.rescan_appimages(cx);
                    }
                    Err(e) => shell.status_message = format!("Uninstall failed: {e}"),
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn clean_duplicate_appimages(&mut self, cx: &mut Context<Self>) {
        let dups = self.appimage_report.duplicates.clone();
        cx.spawn(async move |this, cx| {
            let removed = cx
                .background_executor()
                .spawn(async move {
                    let mut count = 0usize;
                    let mut bytes = 0u64;
                    for grp in dups {
                        for stale in grp.items.into_iter().skip(1) {
                            if let Ok(meta) = std::fs::metadata(&stale) {
                                bytes += meta.len();
                            }
                            if std::fs::remove_file(&stale).is_ok() {
                                count += 1;
                            }
                        }
                    }
                    (count, bytes)
                })
                .await;
            let _ = this.update(cx, |shell, cx| {
                shell.status_message = format!(
                    "Removed {} duplicate AppImage(s), freed {}.",
                    removed.0,
                    format_bytes(removed.1)
                );
                shell.rescan_appimages(cx);
                cx.notify();
            });
        })
        .detach();
    }

    pub fn check_single_appimage_update(&mut self, item: AppImageItem, cx: &mut Context<Self>) {
        let name = item.display_name.clone();
        let id = item.id.clone();
        self.status_message = format!("Checking zsync / release updates for {name}…");
        cx.notify();

        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move { check_for_update(&item) })
                .await;
            let _ = this.update(cx, |shell, cx| {
                match res {
                    Ok(avail) => {
                        shell.status_message = format!("{name}: {}", avail.summary);
                        shell.appimage_updates.insert(id, avail);
                    }
                    Err(err) => {
                        shell.status_message = format!("Update check for {name} failed: {err}");
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn apply_appimage_update(
        &mut self,
        item: AppImageItem,
        avail: UpdateAvailability,
        cx: &mut Context<Self>,
    ) {
        let keep_backup = self.config.appimages.keep_rollback_backup;
        let cfg = self.config.appimages.clone();
        let name = item.display_name.clone();
        self.command_drawer.start(format!("Delta Update: {name}"));
        self.command_drawer
            .push_line(format!("Method: {}", avail.method.label()));
        cx.notify();

        let (tx, rx) = std::sync::mpsc::channel::<String>();
        let path = item.path.clone();

        cx.spawn(async move |this, cx| {
            let handle = cx.background_executor().spawn(async move {
                apply_update(&path, &avail, keep_backup, |msg, pct| {
                    let _ = tx.send(format!("[{:3.0}%] {msg}", pct * 100.0));
                })
            });

            // Stream progress updates to the drawer while the delta runs
            loop {
                while let Ok(line) = rx.try_recv() {
                    let _ = this.update(cx, |shell, cx| {
                        shell.command_drawer.push_line(line);
                        cx.notify();
                    });
                }
                if handle.is_ready() {
                    break;
                }
                Timer::after(Duration::from_millis(80)).await;
            }

            let result = handle.await;
            let _ = this.update(cx, |shell, cx| {
                match result {
                    Ok(stats) => {
                        let saved = stats.total_bytes.saturating_sub(stats.downloaded_bytes);
                        shell.command_drawer.push_line(format!(
                            "✓ Complete ({}) — Downloaded {} / {} (Reused {:.1}%, saved {})",
                            stats.method.label(),
                            format_bytes(stats.downloaded_bytes),
                            format_bytes(stats.total_bytes),
                            stats.savings_percent,
                            format_bytes(saved)
                        ));
                        shell.command_drawer.finish(0);

                        let mut mgr = AppImageManager::new(cfg);
                        let mut ov = mgr.store.get(&item.id);
                        ov.rollback_backup = stats.backup_path;
                        ov.last_delta_saved_bytes = Some(saved);
                        ov.last_updated_at = Some(chrono::Local::now().format("%Y-%m-%d %H:%M").to_string());
                        mgr.store.upsert(item.id.clone(), ov);
                        let _ = mgr.store.save();

                        shell.appimage_updates.remove(&item.id);
                        shell.status_message = format!(
                            "Updated {name} — saved {} via delta!",
                            format_bytes(saved)
                        );
                        shell.rescan_appimages(cx);
                    }
                    Err(e) => {
                        shell.command_drawer.push_line(format!("✗ Error: {e}"));
                        shell.command_drawer.finish(1);
                        shell.status_message = format!("Delta update failed: {e}");
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn rollback_appimage(&mut self, item: AppImageItem, cx: &mut Context<Self>) {
        let mut mgr = AppImageManager::new(self.config.appimages.clone());
        match mgr.rollback(&item) {
            Ok(()) => {
                self.status_message = format!("Rolled back {} to previous binary.", item.display_name);
                self.rescan_appimages(cx);
            }
            Err(e) => self.status_message = format!("Rollback failed: {e}"),
        }
        cx.notify();
    }

    pub fn toggle_appimage_pin(&mut self, item: &AppImageItem, cx: &mut Context<Self>) {
        let mut mgr = AppImageManager::new(self.config.appimages.clone());
        let mut ov = mgr.store.get(&item.id);
        ov.pinned = !ov.pinned;
        mgr.store.upsert(item.id.clone(), ov);
        let _ = mgr.store.save();
        self.rescan_appimages(cx);
    }

    pub fn set_appimage_extract_and_run(
        &mut self,
        item: &AppImageItem,
        val: bool,
        cx: &mut Context<Self>,
    ) {
        let mut mgr = AppImageManager::new(self.config.appimages.clone());
        let mut ov = mgr.store.get(&item.id);
        ov.extract_and_run = val;
        let _ = mgr.apply_overrides(item, ov);
        self.rescan_appimages(cx);
    }

    pub fn set_appimage_sandbox(
        &mut self,
        item: &AppImageItem,
        mode: SandboxMode,
        cx: &mut Context<Self>,
    ) {
        let mut mgr = AppImageManager::new(self.config.appimages.clone());
        let mut ov = mgr.store.get(&item.id);
        ov.sandbox = mode;
        let _ = mgr.apply_overrides(item, ov);
        self.rescan_appimages(cx);
    }

    pub fn save_appimage_inspector_inputs(&mut self, item: AppImageItem, cx: &mut Context<Self>) {
        let update_url = self.ai_update_url_input.read(cx).value().trim().to_string();
        let args_raw = self.ai_args_input.read(cx).value().to_string();
        let env_raw = self.ai_env_input.read(cx).value().to_string();

        let mut mgr = AppImageManager::new(self.config.appimages.clone());
        let mut ov = mgr.store.get(&item.id);
        ov.custom_update_source = if update_url.is_empty() {
            None
        } else {
            Some(update_url)
        };
        ov.extra_args = args_raw
            .split_whitespace()
            .map(String::from)
            .collect();
        ov.env_vars = env_raw
            .split_whitespace()
            .filter_map(|tok| {
                let (k, v) = tok.split_once('=')?;
                Some((k.to_string(), v.to_string()))
            })
            .collect();

        match mgr.apply_overrides(&item, ov) {
            Ok(()) => {
                self.status_message = format!("Saved settings & updated .desktop for {}", item.display_name);
                self.rescan_appimages(cx);
            }
            Err(e) => self.status_message = format!("Save failed: {e}"),
        }
        cx.notify();
    }

    // ---------- Packages & Updates Actions ----------

    pub fn reload_packages(&mut self, cx: &mut Context<Self>) {
        self.packages_loading = true;
        let caps = self.capabilities.clone();
        cx.spawn(async move |this, cx| {
            let (inv, orphans) = cx
                .background_executor()
                .spawn(async move {
                    let inv = load_package_inventory(&caps);
                    let orphans = list_arch_orphans(&caps);
                    (inv, orphans)
                })
                .await;
            let _ = this.update(cx, |shell, cx| {
                shell.packages = inv;
                shell.packages_loading = false;
                shell.arch_orphans = orphans;
                cx.notify();
            });
        })
        .detach();
    }

    pub fn select_package(&mut self, id: &str, cx: &mut Context<Self>) {
        self.selected_pkg_id = Some(id.to_string());
        self.selected_flatpak_perms.clear();
        if let Some(pkg) = self.packages.packages.iter().find(|p| p.id == id).cloned()
            && pkg.source == PackageSource::Flatpak
        {
            let app_id = pkg.name.clone();
            cx.spawn(async move |this, cx| {
                let perms = cx
                    .background_executor()
                    .spawn(async move { inspect_flatpak_permissions(&app_id) })
                    .await;
                let _ = this.update(cx, |shell, cx| {
                    shell.selected_flatpak_perms = perms;
                    cx.notify();
                });
            })
            .detach();
        }
        cx.notify();
    }

    pub fn launch_installed_package(&mut self, pkg: &InstalledPackage, cx: &mut Context<Self>) {
        if let Some(exec) = &pkg.exec_cmd {
            let parts: Vec<String> = exec
                .split_whitespace()
                .filter(|t| !t.starts_with('%'))
                .map(|s| s.trim_matches('"').to_string())
                .collect();
            if let Some((bin, args)) = parts.split_first() {
                match spawn_detached(bin, args, &[]) {
                    Ok(()) => self.status_message = format!("Launched {}", pkg.display_name),
                    Err(e) => self.status_message = format!("Launch failed: {e}"),
                }
            }
        }
        cx.notify();
    }

    pub fn trigger_check_updates(&mut self, cx: &mut Context<Self>) {
        if self.checking_updates {
            return;
        }
        self.checking_updates = true;
        self.status_message = "Checking updates across active package sources…".to_string();
        cx.notify();

        let caps = self.capabilities.clone();
        cx.spawn(async move |this, cx| {
            let updates = cx
                .background_executor()
                .spawn(async move { check_all_updates(&caps) })
                .await;
            let _ = this.update(cx, |shell, cx| {
                shell.checking_updates = false;
                let count = updates.len();
                shell.pending_updates = updates;
                shell.status_message = if count == 0 {
                    "All system packages are up to date.".to_string()
                } else {
                    format!("Found {count} pending package update(s).")
                };
                cx.notify();
            });
        })
        .detach();
    }

    pub fn run_upgrade_action(&mut self, action: UpgradeAction, cx: &mut Context<Self>) {
        self.command_drawer.start(action.title.clone());
        let cmd_preview = format!(
            "$ {}{} {}",
            if action.privileged { "pkexec " } else { "" },
            action.program,
            action.args.join(" ")
        );
        self.command_drawer.push_line(cmd_preview);
        cx.notify();

        let (tx, rx) = std::sync::mpsc::channel::<String>();
        let prog = action.program;
        let args = action.args;
        let priv_flag = action.privileged;

        cx.spawn(async move |this, cx| {
            let handle = cx.background_executor().spawn(async move {
                run_streaming(&prog, &args, priv_flag, |line| {
                    let _ = tx.send(line);
                })
            });

            loop {
                while let Ok(line) = rx.try_recv() {
                    let _ = this.update(cx, |shell, cx| {
                        shell.command_drawer.push_line(line);
                        cx.notify();
                    });
                }
                if handle.is_ready() {
                    break;
                }
                Timer::after(Duration::from_millis(60)).await;
            }

            let res = handle.await;
            let _ = this.update(cx, |shell, cx| {
                match res {
                    Ok(code) => {
                        shell.command_drawer.finish(code);
                        shell.status_message = if code == 0 {
                            "Operation completed successfully.".to_string()
                        } else {
                            format!("Command exited with code {code}.")
                        };
                        shell.reload_packages(cx);
                        shell.trigger_check_updates(cx);
                    }
                    Err(e) => {
                        shell.command_drawer.push_line(format!("Error: {e}"));
                        shell.command_drawer.finish(1);
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn remove_arch_orphans(&mut self, cx: &mut Context<Self>) {
        if self.arch_orphans.is_empty() {
            return;
        }
        let mut args = vec!["-Rns".into(), "--noconfirm".into()];
        args.extend(self.arch_orphans.clone());
        self.run_upgrade_action(
            UpgradeAction {
                title: "Remove Orphaned Arch Packages".into(),
                program: "pacman".into(),
                args,
                privileged: true,
            },
            cx,
        );
    }

    // ---------- Monitor, Services, Connectivity, Devices, Cleaner ----------

    pub fn signal_process(&mut self, pid: u32, name: &str, force: bool, cx: &mut Context<Self>) {
        let res = if force {
            kill_process(pid)
        } else {
            terminate_process(pid)
        };
        self.status_message = match res {
            Ok(()) => format!(
                "Sent {} to {name} (PID {pid})",
                if force { "SIGKILL" } else { "SIGTERM" }
            ),
            Err(e) => format!("Signal failed: {e}"),
        };
        cx.notify();
    }

    pub fn reload_services(&mut self, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            let (sys, usr, auto) = cx
                .background_executor()
                .spawn(async move {
                    (
                        list_systemd_units(ServiceScope::System),
                        list_systemd_units(ServiceScope::User),
                        list_autostart(),
                    )
                })
                .await;
            let _ = this.update(cx, |shell, cx| {
                shell.system_units = sys;
                shell.user_units = usr;
                shell.autostart_entries = auto;
                cx.notify();
            });
        })
        .detach();
    }

    pub fn select_systemd_unit(&mut self, name: String, scope: ServiceScope, cx: &mut Context<Self>) {
        self.selected_unit_name = Some(name.clone());
        cx.notify();
        cx.spawn(async move |this, cx| {
            let logs = cx
                .background_executor()
                .spawn(async move { fetch_unit_logs(&name, scope, 35) })
                .await;
            let _ = this.update(cx, |shell, cx| {
                shell.selected_unit_logs = logs;
                cx.notify();
            });
        })
        .detach();
    }

    pub fn run_systemd_action(
        &mut self,
        name: &str,
        scope: ServiceScope,
        action: &str,
        cx: &mut Context<Self>,
    ) {
        let uname = name.to_string();
        let act = action.to_string();
        self.status_message = format!("Running systemctl {act} {uname}…");
        cx.notify();
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move { control_unit(&uname, scope, &act) })
                .await;
            let _ = this.update(cx, |shell, cx| {
                shell.status_message = match res {
                    Ok(msg) => {
                        shell.reload_services(cx);
                        msg
                    }
                    Err(e) => format!("{e}"),
                };
                cx.notify();
            });
        })
        .detach();
    }

    pub fn toggle_autostart_entry(
        &mut self,
        entry: AutostartEntry,
        enable: bool,
        cx: &mut Context<Self>,
    ) {
        match toggle_autostart(&entry, enable) {
            Ok(()) => {
                self.status_message = format!(
                    "{} autostart for {}",
                    if enable { "Enabled" } else { "Disabled" },
                    entry.name
                );
                self.reload_services(cx);
            }
            Err(e) => self.status_message = format!("Autostart update failed: {e}"),
        }
        cx.notify();
    }

    pub fn reload_connectivity(&mut self, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            let (net, bt) = cx
                .background_executor()
                .spawn(async move { (load_network_snapshot(), load_bluetooth_snapshot()) })
                .await;
            let _ = this.update(cx, |shell, cx| {
                shell.network = net;
                shell.bluetooth = bt;
                cx.notify();
            });
        })
        .detach();
    }

    pub fn toggle_wifi(&mut self, cx: &mut Context<Self>) {
        let next = !self.network.wifi_enabled;
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move { wifi_set_enabled(next) })
                .await;
            let _ = this.update(cx, |shell, cx| {
                match res {
                    Ok(()) => {
                        shell.status_message = format!("Wi-Fi turned {}", if next { "on" } else { "off" });
                        shell.reload_connectivity(cx);
                    }
                    Err(e) => shell.status_message = format!("{e}"),
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn connect_wifi(&mut self, ssid: String, cx: &mut Context<Self>) {
        self.status_message = format!("Connecting to {ssid}…");
        cx.notify();
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move { wifi_connect(&ssid) })
                .await;
            let _ = this.update(cx, |shell, cx| {
                match res {
                    Ok(()) => {
                        shell.status_message = "Connected to Wi-Fi.".to_string();
                        shell.reload_connectivity(cx);
                    }
                    Err(e) => shell.status_message = format!("{e}"),
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn toggle_bluetooth(&mut self, cx: &mut Context<Self>) {
        let next = !self.bluetooth.powered;
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move { bluetooth_set_power(next) })
                .await;
            let _ = this.update(cx, |shell, cx| {
                match res {
                    Ok(()) => {
                        shell.status_message =
                            format!("Bluetooth turned {}", if next { "on" } else { "off" });
                        shell.reload_connectivity(cx);
                    }
                    Err(e) => shell.status_message = format!("{e}"),
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn toggle_bluetooth_device(&mut self, mac: String, connect: bool, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move {
                    if connect {
                        bluetooth_connect(&mac)
                    } else {
                        bluetooth_disconnect(&mac)
                    }
                })
                .await;
            let _ = this.update(cx, |shell, cx| {
                match res {
                    Ok(()) => {
                        shell.status_message = if connect {
                            "Bluetooth device connected.".into()
                        } else {
                            "Bluetooth device disconnected.".into()
                        };
                        shell.reload_connectivity(cx);
                    }
                    Err(e) => shell.status_message = format!("{e}"),
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn reload_devices(&mut self, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            let dev = cx
                .background_executor()
                .spawn(async move { load_devices_snapshot() })
                .await;
            let _ = this.update(cx, |shell, cx| {
                shell.devices = dev;
                cx.notify();
            });
        })
        .detach();
    }

    pub fn toggle_audio_mute(&mut self, cx: &mut Context<Self>) {
        let _ = toggle_volume_mute();
        self.reload_devices(cx);
    }

    pub fn toggle_mic_mute(&mut self, cx: &mut Context<Self>) {
        let _ = toggle_mic_mute();
        self.reload_devices(cx);
    }

    pub fn set_volume(&mut self, pct: u8, cx: &mut Context<Self>) {
        let _ = set_volume_percent(pct);
        self.reload_devices(cx);
    }

    pub fn select_audio_sink(&mut self, sink_id: String, cx: &mut Context<Self>) {
        let _ = set_default_audio_sink(&sink_id);
        self.reload_devices(cx);
    }

    pub fn set_brightness(&mut self, pct: u8, cx: &mut Context<Self>) {
        let _ = set_brightness_percent(pct);
        self.reload_devices(cx);
    }

    pub fn set_power_profile(&mut self, prof: PowerProfile, cx: &mut Context<Self>) {
        match set_power_profile(prof) {
            Ok(()) => {
                self.status_message = format!("Power profile: {}", prof.label());
                self.reload_devices(cx);
            }
            Err(e) => self.status_message = format!("{e}"),
        }
        cx.notify();
    }

    pub fn reload_cleaner(&mut self, cx: &mut Context<Self>) {
        let caps = self.capabilities.clone();
        cx.spawn(async move |this, cx| {
            let targets = cx
                .background_executor()
                .spawn(async move { scan_cleanup_targets(&caps) })
                .await;
            let _ = this.update(cx, |shell, cx| {
                shell.cleanup_targets = targets;
                cx.notify();
            });
        })
        .detach();
    }

    pub fn run_cleanup(&mut self, target: CleanupTarget, cx: &mut Context<Self>) {
        let title = target.title.clone();
        self.status_message = format!("Cleaning {title}…");
        cx.notify();
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move { execute_cleanup(&target) })
                .await;
            let _ = this.update(cx, |shell, cx| {
                shell.status_message = match res {
                    Ok(msg) => {
                        shell.reload_cleaner(cx);
                        msg
                    }
                    Err(e) => format!("Cleanup error: {e}"),
                };
                cx.notify();
            });
        })
        .detach();
    }

    // ---------- Command Palette (Ctrl+K) ----------

    fn build_palette_commands(&self) -> Vec<PaletteCommand> {
        let mut cmds = vec![
            PaletteCommand {
                id: "nav-overview".into(),
                title: "Go to Overview".into(),
                subtitle: "Dashboard, live sparklines, quick controls".into(),
                shortcut: Some("Ctrl+1"),
                icon: IconName::LayoutDashboard,
                action: CommandAction::Navigate(NavSection::Overview),
            },
            PaletteCommand {
                id: "nav-appimages".into(),
                title: "Go to AppImages Hub".into(),
                subtitle: "Organize, integrate & zsync delta-update AppImages".into(),
                shortcut: Some("Ctrl+2"),
                icon: IconName::Inbox,
                action: CommandAction::Navigate(NavSection::AppImages),
            },
            PaletteCommand {
                id: "nav-apps".into(),
                title: "Go to Applications & Packages".into(),
                subtitle: "Browse Pacman, AUR, Flatpak, Snap, APT, DNF".into(),
                shortcut: Some("Ctrl+3"),
                icon: IconName::FolderOpen,
                action: CommandAction::Navigate(NavSection::Applications),
            },
            PaletteCommand {
                id: "nav-updates".into(),
                title: "Go to Update Center".into(),
                subtitle: "Inspect and run pending upgrades".into(),
                shortcut: Some("Ctrl+4"),
                icon: IconName::RotateCw,
                action: CommandAction::Navigate(NavSection::Updates),
            },
            PaletteCommand {
                id: "nav-monitor".into(),
                title: "Go to System Monitor".into(),
                subtitle: "CPU, RAM, GPU, sensors, and process manager".into(),
                shortcut: Some("Ctrl+5"),
                icon: IconName::Cpu,
                action: CommandAction::Navigate(NavSection::Monitor),
            },
            PaletteCommand {
                id: "nav-services".into(),
                title: "Go to Services & Startup".into(),
                subtitle: "Systemd units, journalctl logs, and autostart".into(),
                shortcut: Some("Ctrl+6"),
                icon: IconName::SquareTerminal,
                action: CommandAction::Navigate(NavSection::Services),
            },
            PaletteCommand {
                id: "nav-conn".into(),
                title: "Go to Connectivity".into(),
                subtitle: "Wi-Fi, NetworkManager, listening sockets, Bluetooth".into(),
                shortcut: Some("Ctrl+7"),
                icon: IconName::Network,
                action: CommandAction::Navigate(NavSection::Connectivity),
            },
            PaletteCommand {
                id: "nav-dev".into(),
                title: "Go to Devices & Power".into(),
                subtitle: "PipeWire audio, displays, brightness, battery".into(),
                shortcut: Some("Ctrl+8"),
                icon: IconName::BatteryCharging,
                action: CommandAction::Navigate(NavSection::DevicesPower),
            },
            PaletteCommand {
                id: "nav-storage".into(),
                title: "Go to Storage & Clean".into(),
                subtitle: "Disks, caches, orphans, and cleaner".into(),
                shortcut: Some("Ctrl+9"),
                icon: IconName::HardDrive,
                action: CommandAction::Navigate(NavSection::StorageCleaner),
            },
            PaletteCommand {
                id: "nav-settings".into(),
                title: "Open Appearance & Font Settings".into(),
                subtitle: "Switch Obsidian Dark / Light theme, accents, Google Sans".into(),
                shortcut: Some("Ctrl+,"),
                icon: IconName::Settings,
                action: CommandAction::Navigate(NavSection::Settings),
            },
            PaletteCommand {
                id: "act-theme".into(),
                title: "Toggle Dark / Light Theme".into(),
                subtitle: "Instant switch between Obsidian Dark and Paper Light".into(),
                shortcut: None,
                icon: IconName::Moon,
                action: CommandAction::ToggleTheme,
            },
            PaletteCommand {
                id: "act-check-upd".into(),
                title: "Check All System Updates".into(),
                subtitle: "Poll official repos, AUR, Flatpak, and Snap".into(),
                shortcut: None,
                icon: IconName::RotateCw,
                action: CommandAction::CheckUpdates,
            },
            PaletteCommand {
                id: "act-rescan-ai".into(),
                title: "Rescan AppImage Folders".into(),
                subtitle: "Detect new AppImages and duplicate copies".into(),
                shortcut: None,
                icon: IconName::RefreshCw,
                action: CommandAction::RescanAppImages,
            },
            PaletteCommand {
                id: "act-wifi".into(),
                title: "Toggle Wi-Fi Radio".into(),
                subtitle: "Enable or disable Wi-Fi via NetworkManager".into(),
                shortcut: None,
                icon: IconName::Network,
                action: CommandAction::ToggleWifi,
            },
            PaletteCommand {
                id: "act-bt".into(),
                title: "Toggle Bluetooth Power".into(),
                subtitle: "Power Bluetooth adapter on or off".into(),
                shortcut: None,
                icon: IconName::Globe,
                action: CommandAction::ToggleBluetooth,
            },
            PaletteCommand {
                id: "act-mute".into(),
                title: "Toggle Audio Mute".into(),
                subtitle: "Mute or unmute default PipeWire output".into(),
                shortcut: None,
                icon: IconName::Mic,
                action: CommandAction::ToggleMute,
            },
        ];

        for ai in self.appimage_report.items.iter().take(20) {
            cmds.push(PaletteCommand {
                id: format!("launch-ai-{}", ai.id),
                title: format!("Launch {}", ai.display_name),
                subtitle: format!("AppImage · {}", ai.path.display()),
                shortcut: None,
                icon: IconName::Play,
                action: CommandAction::LaunchAppImage(ai.id.clone()),
            });
        }

        cmds
    }

    fn execute_palette_action(
        &mut self,
        action: CommandAction,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.command_palette_open = false;
        match action {
            CommandAction::Navigate(sec) => self.navigate(sec, cx),
            CommandAction::ToggleTheme => self.toggle_dark_light(window, cx),
            CommandAction::RefreshAll => self.refresh_active(cx),
            CommandAction::CheckUpdates => {
                self.navigate(NavSection::Updates, cx);
                self.trigger_check_updates(cx);
            }
            CommandAction::RescanAppImages => {
                self.navigate(NavSection::AppImages, cx);
                self.rescan_appimages(cx);
            }
            CommandAction::ToggleWifi => self.toggle_wifi(cx),
            CommandAction::ToggleBluetooth => self.toggle_bluetooth(cx),
            CommandAction::ToggleMute => self.toggle_audio_mute(cx),
            CommandAction::LaunchAppImage(id) => {
                if let Some(item) = self.appimage_report.items.iter().find(|i| i.id == id).cloned() {
                    self.launch_appimage(&item, cx);
                }
            }
        }
    }

    // ---------- Layout Pieces ----------

    fn render_sidebar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let p = &self.palette;
        let mono = SharedString::from(self.resolved_mono_font.clone());

        let nav_row = |section: NavSection, badge: Option<(String, Hsla, Hsla)>, cx: &mut Context<Self>| {
            let active = self.active_section == section;
            div()
                .id(SharedString::from(format!("nav-{}", section.title())))
                .w_full()
                .px(px(10.0))
                .py(px(7.0))
                .rounded(px(7.0))
                .bg(if active {
                    p.surface_active
                } else {
                    hsla(0., 0., 0., 0.)
                })
                .hover(|s| s.bg(p.surface_hover))
                .cursor_pointer()
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.navigate(section, cx);
                }))
                .child(
                    h_flex()
                        .w_full()
                        .justify_between()
                        .items_center()
                        .child(
                            h_flex()
                                .gap(px(9.0))
                                .items_center()
                                .child(
                                    Icon::new(section.icon())
                                        .size(px(15.0))
                                        .text_color(if active {
                                            p.text_primary
                                        } else {
                                            p.text_muted
                                        }),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .font_weight(if active {
                                            FontWeight::MEDIUM
                                        } else {
                                            FontWeight::NORMAL
                                        })
                                        .text_color(if active {
                                            p.text_primary
                                        } else {
                                            p.text_secondary
                                        })
                                        .child(section.title()),
                                ),
                        )
                        .when_some(badge, |el, (txt, bg, fg)| el.child(pill(txt, bg, fg))),
                )
        };

        let ai_badge = if self.appimage_report.inbox_count > 0 {
            Some((
                format!("{} new", self.appimage_report.inbox_count),
                p.warning_soft,
                p.warning,
            ))
        } else if !self.appimage_report.items.is_empty() {
            Some((
                self.appimage_report.items.len().to_string(),
                p.surface_elevated,
                p.text_muted,
            ))
        } else {
            None
        };

        let upd_badge = if !self.pending_updates.is_empty() {
            Some((
                self.pending_updates.len().to_string(),
                p.accent_soft,
                p.accent,
            ))
        } else {
            None
        };

        v_flex()
            .w(px(222.0))
            .h_full()
            .flex_shrink_0()
            .bg(p.sidebar_bg)
            .border_r_1()
            .border_color(p.border_subtle)
            .justify_between()
            .child(
                v_flex()
                    .w_full()
                    .p(px(12.0))
                    .gap(px(14.0))
                    // Brand header
                    .child(
                        h_flex()
                            .px(px(6.0))
                            .py(px(4.0))
                            .items_center()
                            .justify_between()
                            .child(
                                h_flex()
                                    .gap(px(8.0))
                                    .items_center()
                                    .child(
                                        div()
                                            .size(px(22.0))
                                            .rounded(px(6.0))
                                            .bg(p.accent_soft)
                                            .border_1()
                                            .border_color(p.border_strong)
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .font_weight(FontWeight::BOLD)
                                                    .text_color(p.accent)
                                                    .child("V"),
                                            ),
                                    )
                                    .child(
                                        v_flex()
                                            .child(
                                                div()
                                                    .text_sm()
                                                    .font_weight(FontWeight::SEMIBOLD)
                                                    .text_color(p.text_primary)
                                                    .child("Veyra"),
                                            )
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .text_color(p.text_muted)
                                                    .child(self.distro.name.clone()),
                                            ),
                                    ),
                            ),
                    )
                    // Software Group
                    .child(
                        v_flex()
                            .gap(px(3.0))
                            .child(div().px(px(10.0)).pb(px(3.0)).child(section_eyebrow("SOFTWARE", p)))
                            .child(nav_row(NavSection::AppImages, ai_badge, cx))
                            .child(nav_row(NavSection::Applications, None, cx))
                            .child(nav_row(NavSection::Updates, upd_badge, cx)),
                    )
                    // System Group
                    .child(
                        v_flex()
                            .gap(px(3.0))
                            .child(div().px(px(10.0)).pb(px(3.0)).child(section_eyebrow("SYSTEM", p)))
                            .child(nav_row(NavSection::Overview, None, cx))
                            .child(nav_row(NavSection::Monitor, None, cx))
                            .child(nav_row(NavSection::Services, None, cx)),
                    )
                    // Hardware Group
                    .child(
                        v_flex()
                            .gap(px(3.0))
                            .child(div().px(px(10.0)).pb(px(3.0)).child(section_eyebrow("HARDWARE", p)))
                            .child(nav_row(NavSection::Connectivity, None, cx))
                            .child(nav_row(NavSection::DevicesPower, None, cx))
                            .child(nav_row(NavSection::StorageCleaner, None, cx)),
                    ),
            )
            // Bottom Settings & Mini Telemetry
            .child(
                v_flex()
                    .w_full()
                    .p(px(12.0))
                    .gap(px(8.0))
                    .border_t_1()
                    .border_color(p.border_subtle)
                    .child(nav_row(NavSection::Settings, None, cx))
                    .child(
                        h_flex()
                            .px(px(10.0))
                            .py(px(5.0))
                            .rounded(px(6.0))
                            .bg(p.surface)
                            .border_1()
                            .border_color(p.border_subtle)
                            .justify_between()
                            .text_xs()
                            .font_family(mono)
                            .text_color(p.text_muted)
                            .child(format!("CPU {:.0}%", self.telemetry_snapshot.cpu_usage))
                            .child(format!("RAM {:.0}%", self.telemetry_snapshot.memory_percent())),
                    ),
            )
    }

    fn render_topbar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let p = &self.palette;
        h_flex()
            .w_full()
            .h(px(46.0))
            .px(px(16.0))
            .bg(p.topbar_bg)
            .border_b_1()
            .border_color(p.border_subtle)
            .justify_between()
            .items_center()
            .flex_shrink_0()
            // Left: Active section title + subtitle
            .child(
                h_flex()
                    .flex_1()
                    .min_w_0()
                    .gap(px(10.0))
                    .items_center()
                    .overflow_hidden()
                    .child(
                        div()
                            .text_sm()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(p.text_primary)
                            .flex_shrink_0()
                            .child(self.active_section.title()),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(p.text_muted)
                            .truncate()
                            .child(self.active_section.subtitle()),
                    ),
            )
            // Center: Lycoris-style Command Palette trigger pill
            .child(
                div()
                    .id("topbar-cmd-palette")
                    .w(px(260.0))
                    .flex_shrink_0()
                    .mx(px(10.0))
                    .px(px(10.0))
                    .py(px(5.0))
                    .rounded(px(7.0))
                    .bg(p.surface)
                    .border_1()
                    .border_color(p.border_subtle)
                    .hover(|s| s.bg(p.surface_hover).border_color(p.border_strong))
                    .cursor_pointer()
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.toggle_command_palette(window, cx);
                    }))
                    .child(
                        h_flex()
                            .w_full()
                            .justify_between()
                            .items_center()
                            .child(
                                h_flex()
                                    .gap(px(8.0))
                                    .items_center()
                                    .child(Icon::new(IconName::Search).size(px(13.0)).text_color(p.text_muted))
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(p.text_muted)
                                            .child("Search or run a command…"),
                                    ),
                            )
                            .child(keycap("Ctrl K", p)),
                    ),
            )
            // Right: Quick actions
            .child(
                h_flex()
                    .gap(px(6.0))
                    .items_center()
                    .child(
                        Button::new("tb-refresh")
                            .xsmall()
                            .ghost()
                            .icon(IconName::RefreshCw)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.refresh_active(cx);
                            })),
                    )
                    .child(
                        Button::new("tb-theme")
                            .xsmall()
                            .ghost()
                            .icon(if p.is_dark {
                                IconName::Sun
                            } else {
                                IconName::Moon
                            })
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.toggle_dark_light(window, cx);
                            })),
                    )
                    .child(
                        Button::new("tb-drawer")
                            .xsmall()
                            .ghost()
                            .icon(IconName::SquareTerminal)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.command_drawer.open = !this.command_drawer.open;
                                cx.notify();
                            })),
                    ),
            )
    }

    fn render_command_drawer(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let p = &self.palette;
        let mono = SharedString::from(self.resolved_mono_font.clone());
        let dr = &self.command_drawer;

        let status_pill = if dr.running {
            pill("Running…", p.accent_soft, p.accent)
        } else if dr.exit_code == Some(0) {
            pill("Success", p.success_soft, p.success)
        } else if let Some(code) = dr.exit_code {
            pill(format!("Exit {code}"), p.danger_soft, p.danger)
        } else {
            pill("Idle", p.surface_active, p.text_muted)
        };

        let mut log_col = v_flex().w_full().gap(px(2.0));
        for line in dr.lines.iter().rev().take(12).rev() {
            log_col = log_col.child(
                div()
                    .text_xs()
                    .font_family(mono.clone())
                    .text_color(p.text_secondary)
                    .truncate()
                    .child(line.clone()),
            );
        }

        v_flex()
            .w_full()
            .h(px(195.0))
            .flex_shrink_0()
            .bg(p.sidebar_bg)
            .border_t_1()
            .border_color(p.border_strong)
            .p(px(10.0))
            .gap(px(8.0))
            .child(
                h_flex()
                    .w_full()
                    .justify_between()
                    .items_center()
                    .child(
                        h_flex()
                            .gap(px(8.0))
                            .items_center()
                            .child(Icon::new(IconName::SquareTerminal).size(px(14.0)).text_color(p.text_muted))
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(p.text_primary)
                                    .child(if dr.title.is_empty() {
                                        "Task Output".to_string()
                                    } else {
                                        dr.title.clone()
                                    }),
                            )
                            .child(status_pill),
                    )
                    .child(
                        Button::new("drawer-close")
                            .xsmall()
                            .ghost()
                            .icon(IconName::Close)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.command_drawer.open = false;
                                cx.notify();
                            })),
                    ),
            )
            .child(
                div()
                    .flex_1()
                    .w_full()
                    .p(px(8.0))
                    .rounded(px(6.0))
                    .bg(p.input_bg)
                    .border_1()
                    .border_color(p.border_subtle)
                    .overflow_hidden()
                    .child(log_col),
            )
    }

    fn render_statusbar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let p = &self.palette;
        h_flex()
            .w_full()
            .h(px(28.0))
            .px(px(14.0))
            .bg(p.topbar_bg)
            .border_t_1()
            .border_color(p.border_subtle)
            .justify_between()
            .items_center()
            .flex_shrink_0()
            .child(
                h_flex()
                    .gap(px(12.0))
                    .items_center()
                    .child(
                        div()
                            .text_xs()
                            .text_color(p.text_secondary)
                            .child(self.status_message.clone()),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(p.text_muted)
                            .child(format!(
                                "{} · {}",
                                self.distro.session.label(),
                                self.capabilities.active_package_backends().join(" · ")
                            )),
                    ),
            )
            .child(
                h_flex()
                    .gap(px(10.0))
                    .items_center()
                    .child(
                        div()
                            .text_xs()
                            .text_color(p.text_muted)
                            .child(format!("Font: {}", self.resolved_ui_font)),
                    )
                    .child(
                        div()
                            .id("sb-cmd")
                            .cursor_pointer()
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.toggle_command_palette(window, cx);
                            }))
                            .child(
                                h_flex()
                                    .gap(px(5.0))
                                    .items_center()
                                    .child(keycap("Ctrl K", p))
                                    .child(div().text_xs().text_color(p.text_muted).child("Commands")),
                            ),
                    ),
            )
    }

    fn render_command_palette(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let p = &self.palette;
        let query = self.palette_input.read(cx).value().to_lowercase();
        let all = self.build_palette_commands();
        let matches: Vec<PaletteCommand> = all
            .into_iter()
            .filter(|c| {
                query.is_empty()
                    || c.title.to_lowercase().contains(&query)
                    || c.subtitle.to_lowercase().contains(&query)
            })
            .take(10)
            .collect();

        let mut list = v_flex().w_full().gap(px(2.0)).p(px(6.0));
        for cmd in matches {
            let act = cmd.action.clone();
            list = list.child(
                div()
                    .id(SharedString::from(format!("pal-{}", cmd.id)))
                    .w_full()
                    .px(px(10.0))
                    .py(px(8.0))
                    .rounded(px(7.0))
                    .hover(|s| s.bg(p.surface_hover))
                    .cursor_pointer()
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.execute_palette_action(act.clone(), window, cx);
                    }))
                    .child(
                        h_flex()
                            .w_full()
                            .justify_between()
                            .items_center()
                            .child(
                                h_flex()
                                    .gap(px(10.0))
                                    .items_center()
                                    .child(Icon::new(cmd.icon).size(px(14.0)).text_color(p.accent))
                                    .child(
                                        v_flex()
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .font_weight(FontWeight::MEDIUM)
                                                    .text_color(p.text_primary)
                                                    .child(cmd.title),
                                            )
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .text_color(p.text_muted)
                                                    .child(cmd.subtitle),
                                            ),
                                    ),
                            )
                            .when_some(cmd.shortcut, |el, sc| el.child(keycap(sc, p))),
                    ),
            );
        }

        // Translucent backdrop + floating Obsidian modal
        div()
            .id("palette-backdrop")
            .absolute()
            .inset_0()
            .bg(rgba(0x00000088))
            .flex()
            .items_start()
            .justify_center()
            .pt(px(84.0))
            .on_click(cx.listener(|this, _, _, cx| {
                this.command_palette_open = false;
                cx.notify();
            }))
            .child(
                div()
                    .id("palette-card")
                    .w(px(560.0))
                    .rounded(px(12.0))
                    .bg(p.surface_elevated)
                    .border_1()
                    .border_color(p.border_strong)
                    .shadow_lg()
                    .overflow_hidden()
                    .on_click(|_, _, cx| cx.stop_propagation())
                    .child(
                        v_flex()
                            .w_full()
                            .child(
                                div()
                                    .w_full()
                                    .p(px(10.0))
                                    .border_b_1()
                                    .border_color(p.border_subtle)
                                    .child(Input::new(&self.palette_input)),
                            )
                            .child(list),
                    ),
            )
    }
}

impl Render for VeyraShell {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = self.palette;
        let ui_font = SharedString::from(self.resolved_ui_font.clone());

        let active_view: AnyElement = match self.active_section {
            NavSection::Overview => views::overview::render_overview(self, cx).into_any_element(),
            NavSection::AppImages => views::appimages::render_appimages(self, cx).into_any_element(),
            NavSection::Applications => {
                views::packages::render_applications(self, cx).into_any_element()
            }
            NavSection::Updates => views::packages::render_updates(self, cx).into_any_element(),
            NavSection::Monitor => views::monitor::render_monitor(self, cx).into_any_element(),
            NavSection::Services => views::services::render_services(self, cx).into_any_element(),
            NavSection::Connectivity => {
                views::connectivity::render_connectivity(self, cx).into_any_element()
            }
            NavSection::DevicesPower => views::devices::render_devices(self, cx).into_any_element(),
            NavSection::StorageCleaner => {
                views::storage::render_storage(self, cx).into_any_element()
            }
            NavSection::Settings => views::settings::render_settings(self, cx).into_any_element(),
        };

        div()
            .id("veyra-root")
            .track_focus(&self.focus_handle)
            .key_context("Veyra")
            .on_action(cx.listener(|_, _: &QuitApp, _, cx| cx.quit()))
            .on_action(cx.listener(|this, _: &ToggleCommandPalette, window, cx| {
                this.toggle_command_palette(window, cx);
            }))
            .on_action(cx.listener(|this, _: &CloseOverlay, _, cx| {
                this.close_overlay(cx);
            }))
            .on_action(cx.listener(|this, _: &RefreshActive, _, cx| {
                this.refresh_active(cx);
            }))
            .on_action(cx.listener(|this, _: &ToggleTheme, window, cx| {
                this.toggle_dark_light(window, cx);
            }))
            .on_action(cx.listener(|this, _: &GoOverview, _, cx| {
                this.navigate(NavSection::Overview, cx);
            }))
            .on_action(cx.listener(|this, _: &GoAppImages, _, cx| {
                this.navigate(NavSection::AppImages, cx);
            }))
            .on_action(cx.listener(|this, _: &GoApps, _, cx| {
                this.navigate(NavSection::Applications, cx);
            }))
            .on_action(cx.listener(|this, _: &GoUpdates, _, cx| {
                this.navigate(NavSection::Updates, cx);
            }))
            .on_action(cx.listener(|this, _: &GoMonitor, _, cx| {
                this.navigate(NavSection::Monitor, cx);
            }))
            .on_action(cx.listener(|this, _: &GoServices, _, cx| {
                this.navigate(NavSection::Services, cx);
            }))
            .on_action(cx.listener(|this, _: &GoConnectivity, _, cx| {
                this.navigate(NavSection::Connectivity, cx);
            }))
            .on_action(cx.listener(|this, _: &GoDevices, _, cx| {
                this.navigate(NavSection::DevicesPower, cx);
            }))
            .on_action(cx.listener(|this, _: &GoStorage, _, cx| {
                this.navigate(NavSection::StorageCleaner, cx);
            }))
            .on_action(cx.listener(|this, _: &GoSettings, _, cx| {
                this.navigate(NavSection::Settings, cx);
            }))
            .relative()
            .size_full()
            .bg(p.window_bg)
            .text_color(p.text_primary)
            .font_family(ui_font)
            .flex()
            .flex_col()
            .child(
                h_flex()
                    .flex_1()
                    .w_full()
                    .overflow_hidden()
                    .child(self.render_sidebar(cx))
                    .child(
                        v_flex()
                            .flex_1()
                            .min_w_0()
                            .h_full()
                            .overflow_hidden()
                            .child(self.render_topbar(cx))
                            .child(
                                div()
                                    .id("veyra-scroll-canvas")
                                    .flex_1()
                                    .min_w_0()
                                    .w_full()
                                    .overflow_y_scroll()
                                    .p(px(18.0))
                                    .child(active_view),
                            )
                            .when(self.command_drawer.open, |el| {
                                el.child(self.render_command_drawer(cx))
                            }),
                    ),
            )
            .child(self.render_statusbar(cx))
            .when(self.command_palette_open, |el| {
                el.child(self.render_command_palette(cx))
            })
    }
}
