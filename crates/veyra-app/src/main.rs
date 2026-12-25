extern crate gpui_kit as gpui;

use gpui_kit::assets::Assets;
use gpui_kit::*;
use tracing_subscriber::EnvFilter;
use veyra_core::VeyraConfig;
use veyra_ui::{
    CloseOverlay, GoAppImages, GoApps, GoConnectivity, GoDevices, GoMonitor, GoOverview,
    GoServices, GoSettings, GoStorage, GoUpdates, QuitApp, RefreshActive, ToggleCommandPalette,
    ToggleTheme, VeyraShell,
};

fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("veyra=info")),
        )
        .init();

    let cfg = VeyraConfig::load_or_default();
    let background = if cfg.appearance.translucent {
        WindowBackgroundAppearance::Blurred
    } else {
        WindowBackgroundAppearance::Opaque
    };

    gpui_kit::application()
        .with_assets(Assets)
        .run(move |cx| {
            gpui_kit::init(cx);

            cx.bind_keys([
                KeyBinding::new("ctrl-q", QuitApp, None),
                KeyBinding::new("ctrl-k", ToggleCommandPalette, None),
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
                KeyBinding::new("ctrl-,", GoSettings, None),
            ]);

            let window_options = WindowOptions {
                app_id: Some("dev.veyra.ControlCenter".to_string()),
                window_bounds: Some(WindowBounds::centered(
                    None,
                    size(px(1260.0), px(820.0)),
                    cx,
                )),
                window_min_size: Some(size(px(960.0), px(620.0))),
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
