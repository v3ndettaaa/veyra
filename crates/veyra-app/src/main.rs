extern crate gpui_kit as gpui;

use gpui_kit::assets::Assets as KitAssets;
use gpui_kit::*;
use std::borrow::Cow;
use tracing_subscriber::EnvFilter;
use veyra_core::VeyraConfig;
use veyra_ui::{
    CloseOverlay, GoAppImages, GoApps, GoConnectivity, GoDevices, GoDiscover, GoFonts, GoMonitor,
    GoOverview, GoServices, GoSettings, GoStorage, GoUpdates, QuitApp, RefreshActive,
    ToggleCommandPalette, ToggleSidebar, ToggleTheme, VeyraShell,
};

const VEYRA_MARK_22: &[u8] = include_bytes!("../../../assets/icons/veyra-mark-22.png");
const VEYRA_MARK_44: &[u8] = include_bytes!("../../../assets/icons/veyra-mark-44.png");
const VEYRA_MARK_62: &[u8] = include_bytes!("../../../assets/icons/veyra-mark-62.png");
const VEYRA_MARK_124: &[u8] = include_bytes!("../../../assets/icons/veyra-mark-124.png");
const VEYRA_ICON_256: &[u8] = include_bytes!("../../../assets/icons/veyra-256.png");

/// Composite asset source serving Veyra's custom HiDPI icons alongside `gpui-kit`'s icons.
struct VeyraAssets;

impl AssetSource for VeyraAssets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        match path {
            "icons/veyra-mark-22.png" => Ok(Some(Cow::Borrowed(VEYRA_MARK_22))),
            "icons/veyra-mark-44.png" => Ok(Some(Cow::Borrowed(VEYRA_MARK_44))),
            "icons/veyra-mark-62.png" => Ok(Some(Cow::Borrowed(VEYRA_MARK_62))),
            "icons/veyra-mark-124.png" => Ok(Some(Cow::Borrowed(VEYRA_MARK_124))),
            "icons/veyra-256.png" => Ok(Some(Cow::Borrowed(VEYRA_ICON_256))),
            other => KitAssets.load(other),
        }
    }

    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        let mut items = KitAssets.list(path)?;
        for key in [
            "icons/veyra-mark-22.png",
            "icons/veyra-mark-44.png",
            "icons/veyra-mark-62.png",
            "icons/veyra-mark-124.png",
            "icons/veyra-256.png",
        ] {
            if key.starts_with(path) {
                items.push(key.into());
            }
        }
        Ok(items)
    }
}

fn main() {
    if std::env::args_os().nth(1).as_deref() == Some(std::ffi::OsStr::new(veyra_system::displays::GUARD)) {
        return veyra_system::displays::guard_main();
    }
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("veyra=info")),
        )
        .init();

    let cfg = VeyraConfig::load_or_default();
    let force_light = std::env::var("VEYRA_THEME")
        .is_ok_and(|v| v.eq_ignore_ascii_case("light"));
    let is_light = force_light || cfg.appearance.theme == veyra_core::ThemePreference::Light;
    let background = if cfg.appearance.translucent && !is_light {
        WindowBackgroundAppearance::Blurred
    } else {
        WindowBackgroundAppearance::Opaque
    };

    gpui_kit::application()
        .with_assets(VeyraAssets)
        .run(move |cx| {
            gpui_kit::init(cx);

            cx.bind_keys([
                KeyBinding::new("ctrl-q", QuitApp, None),
                KeyBinding::new("ctrl-k", ToggleCommandPalette, None),
                KeyBinding::new("ctrl-b", ToggleSidebar, None),
                KeyBinding::new("escape", CloseOverlay, None),
                KeyBinding::new("ctrl-r", RefreshActive, None),
                KeyBinding::new("ctrl-shift-t", ToggleTheme, None),
                KeyBinding::new("ctrl-1", GoOverview, None),
                KeyBinding::new("ctrl-2", GoAppImages, None),
                KeyBinding::new("ctrl-3", GoApps, None),
                KeyBinding::new("ctrl-4", GoUpdates, None),
                KeyBinding::new("ctrl-5", GoMonitor, None),
                KeyBinding::new("ctrl-6", GoServices, None),
                KeyBinding::new("ctrl-7", GoConnectivity, None),
                KeyBinding::new("ctrl-8", GoDevices, None),
                KeyBinding::new("ctrl-9", GoStorage, None),
                KeyBinding::new("ctrl-0", GoFonts, None),
                KeyBinding::new("ctrl-d", GoDiscover, None),
                KeyBinding::new("ctrl-,", GoSettings, None),
            ]);

            let window_options = WindowOptions {
                app_id: Some("dev.veyra.ControlCenter".to_string()),
                window_bounds: Some(WindowBounds::centered(
                    None,
                    size(px(1280.0), px(820.0)),
                    cx,
                )),
                window_min_size: Some(size(px(900.0), px(580.0))),
                titlebar: Some(TitlebarOptions {
                    title: Some("Veyra".into()),
                    appears_transparent: true,
                    ..Default::default()
                }),
                window_background: background,
                ..Default::default()
            };

            gpui_kit::open_window(window_options, cx, |window, cx| {
                cx.new(|cx| VeyraShell::new(window, cx))
            })
            .detach_and_log_err(cx);

            cx.activate(true);
        });
}
