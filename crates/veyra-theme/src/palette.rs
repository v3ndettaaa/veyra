use gpui_kit::component::{Theme, ThemeMode};
use gpui_kit::{App, Hsla, SharedString, Window, hsla, px, rgb, rgba};
use veyra_core::{AccentPreset, AppearanceConfig, ThemePreference, run_capture};

/// Lycoris-inspired Obsidian Dark & Paper Light semantic palette for Veyra.
#[derive(Debug, Clone, Copy)]
pub struct VeyraPalette {
    pub is_dark: bool,
    pub window_bg: Hsla,
    pub sidebar_bg: Hsla,
    pub topbar_bg: Hsla,
    pub surface: Hsla,
    pub surface_elevated: Hsla,
    pub surface_hover: Hsla,
    pub surface_active: Hsla,
    pub input_bg: Hsla,
    pub border_subtle: Hsla,
    pub border_strong: Hsla,
    pub text_primary: Hsla,
    pub text_secondary: Hsla,
    pub text_muted: Hsla,
    pub accent: Hsla,
    pub accent_soft: Hsla,
    pub accent_fg: Hsla,
    pub success: Hsla,
    pub success_soft: Hsla,
    pub warning: Hsla,
    pub warning_soft: Hsla,
    pub danger: Hsla,
    pub danger_soft: Hsla,
    pub info: Hsla,
    pub info_soft: Hsla,
}

impl VeyraPalette {
    pub fn from_config(cfg: &AppearanceConfig) -> Self {
        let is_dark = match cfg.theme {
            ThemePreference::Dark => true,
            ThemePreference::Light => false,
            ThemePreference::System => detect_system_dark_mode(),
        };

        let alpha = if cfg.translucent {
            cfg.opacity.clamp(0.68, 1.0)
        } else {
            1.0
        };

        let (accent, accent_fg) = accent_colors(cfg.accent, is_dark);

        if is_dark {
            let mut window_bg: Hsla = rgb(0x0B0B0E).into();
            window_bg.a = alpha;

            let mut sidebar_bg: Hsla = rgb(0x111116).into();
            sidebar_bg.a = (alpha + 0.04).min(1.0);

            let mut topbar_bg: Hsla = rgb(0x0F0F13).into();
            topbar_bg.a = (alpha + 0.03).min(1.0);

            let mut surface: Hsla = rgb(0x15151B).into();
            surface.a = if cfg.translucent { 0.88 } else { 1.0 };

            let mut surface_elevated: Hsla = rgb(0x1B1B22).into();
            surface_elevated.a = if cfg.translucent { 0.94 } else { 1.0 };

            let mut accent_soft = accent;
            accent_soft.a = 0.16;

            Self {
                is_dark: true,
                window_bg,
                sidebar_bg,
                topbar_bg,
                surface,
                surface_elevated,
                surface_hover: rgba(0xFFFFFF0D).into(),
                surface_active: rgba(0xFFFFFF16).into(),
                input_bg: rgba(0x09090CE6).into(),
                border_subtle: rgba(0xFFFFFF12).into(),
                border_strong: rgba(0xFFFFFF22).into(),
                text_primary: rgb(0xEFEFF4).into(),
                text_secondary: rgb(0x9C9CA9).into(),
                text_muted: rgb(0x6B6B78).into(),
                accent,
                accent_soft,
                accent_fg,
                success: rgb(0x4ADE80).into(),
                success_soft: rgba(0x4ADE8020).into(),
                warning: rgb(0xFBBF24).into(),
                warning_soft: rgba(0xFBBF2420).into(),
                danger: rgb(0xF87171).into(),
                danger_soft: rgba(0xF8717120).into(),
                info: rgb(0x60A5FA).into(),
                info_soft: rgba(0x60A5FA20).into(),
            }
        } else {
            let mut window_bg: Hsla = rgb(0xF6F6F9).into();
            window_bg.a = alpha;

            let mut sidebar_bg: Hsla = rgb(0xEFEFF4).into();
            sidebar_bg.a = (alpha + 0.04).min(1.0);

            let mut topbar_bg: Hsla = rgb(0xF3F3F7).into();
            topbar_bg.a = (alpha + 0.03).min(1.0);

            let mut accent_soft = accent;
            accent_soft.a = 0.12;

            Self {
                is_dark: false,
                window_bg,
                sidebar_bg,
                topbar_bg,
                surface: rgb(0xFFFFFF).into(),
                surface_elevated: rgb(0xFFFFFF).into(),
                surface_hover: rgba(0x0000000A).into(),
                surface_active: rgba(0x00000014).into(),
                input_bg: rgb(0xFFFFFF).into(),
                border_subtle: rgba(0x00000014).into(),
                border_strong: rgba(0x00000026).into(),
                text_primary: rgb(0x14141A).into(),
                text_secondary: rgb(0x525260).into(),
                text_muted: rgb(0x828290).into(),
                accent,
                accent_soft,
                accent_fg,
                success: rgb(0x16A34A).into(),
                success_soft: rgba(0x16A34A1C).into(),
                warning: rgb(0xD97706).into(),
                warning_soft: rgba(0xD977061C).into(),
                danger: rgb(0xDC2626).into(),
                danger_soft: rgba(0xDC26261C).into(),
                info: rgb(0x2563EB).into(),
                info_soft: rgba(0x2563EB1C).into(),
            }
        }
    }
}

fn accent_colors(preset: AccentPreset, is_dark: bool) -> (Hsla, Hsla) {
    match (preset, is_dark) {
        (AccentPreset::Slate, true) => (rgb(0x94A3B8).into(), rgb(0x0B0B0E).into()),
        (AccentPreset::Slate, false) => (rgb(0x334155).into(), rgb(0xFFFFFF).into()),
        (AccentPreset::Violet, true) => (rgb(0xA78BFA).into(), rgb(0x0D0B14).into()),
        (AccentPreset::Violet, false) => (rgb(0x7C3AED).into(), rgb(0xFFFFFF).into()),
        (AccentPreset::Sky, true) => (rgb(0x38BDF8).into(), rgb(0x08131A).into()),
        (AccentPreset::Sky, false) => (rgb(0x0284C7).into(), rgb(0xFFFFFF).into()),
        (AccentPreset::Emerald, true) => (rgb(0x34D399).into(), rgb(0x071712).into()),
        (AccentPreset::Emerald, false) => (rgb(0x059669).into(), rgb(0xFFFFFF).into()),
        (AccentPreset::Amber, true) => (rgb(0xFBBF24).into(), rgb(0x1A1305).into()),
        (AccentPreset::Amber, false) => (rgb(0xD97706).into(), rgb(0xFFFFFF).into()),
        (AccentPreset::Rose, true) => (rgb(0xFB7185).into(), rgb(0x1A0A0E).into()),
        (AccentPreset::Rose, false) => (rgb(0xE11D48).into(), rgb(0xFFFFFF).into()),
        (AccentPreset::Mono, true) => (rgb(0xE4E4EA).into(), rgb(0x0B0B0E).into()),
        (AccentPreset::Mono, false) => (rgb(0x18181B).into(), rgb(0xFFFFFF).into()),
    }
}

/// Applies Veyra's theme, palette, and font configuration onto `gpui-kit`'s global `Theme`.
pub fn apply_theme(
    cfg: &AppearanceConfig,
    resolved_ui_font: &str,
    resolved_mono_font: &str,
    window: Option<&mut Window>,
    cx: &mut App,
) -> VeyraPalette {
    let palette = VeyraPalette::from_config(cfg);
    let mode = if palette.is_dark {
        ThemeMode::Dark
    } else {
        ThemeMode::Light
    };

    Theme::change(mode, window, cx);

    let theme = Theme::global_mut(cx);
    theme.font_family = SharedString::from(resolved_ui_font.to_string());
    theme.font_size = px(cfg.font_size);
    theme.mono_font_family = SharedString::from(resolved_mono_font.to_string());
    theme.mono_font_size = px(cfg.mono_font_size);
    theme.radius = px(7.0);
    theme.radius_lg = px(10.0);
    theme.shadow = !palette.is_dark;

    theme.colors.background = palette.window_bg;
    theme.colors.foreground = palette.text_primary;
    theme.colors.border = palette.border_subtle;
    theme.colors.muted = palette.surface;
    theme.colors.muted_foreground = palette.text_secondary;
    theme.colors.secondary = palette.surface_elevated;
    theme.colors.secondary_hover = palette.surface_hover;
    theme.colors.secondary_active = palette.surface_active;
    theme.colors.secondary_foreground = palette.text_primary;
    theme.colors.primary = palette.accent;
    theme.colors.primary_foreground = palette.accent_fg;
    theme.colors.accent = palette.surface_hover;
    theme.colors.accent_foreground = palette.text_primary;
    theme.colors.sidebar = palette.sidebar_bg;
    theme.colors.sidebar_border = palette.border_subtle;
    theme.colors.sidebar_foreground = palette.text_primary;
    theme.colors.sidebar_accent = palette.surface_active;
    theme.colors.sidebar_accent_foreground = palette.text_primary;
    theme.colors.popover = palette.surface_elevated;
    theme.colors.popover_foreground = palette.text_primary;
    theme.colors.input = palette.border_strong;
    theme.colors.ring = palette.accent;
    theme.colors.title_bar = palette.topbar_bg;
    theme.colors.title_bar_border = palette.border_subtle;
    theme.colors.list = hsla(0.0, 0.0, 0.0, 0.0);
    theme.colors.list_hover = palette.surface_hover;
    theme.colors.list_active = palette.surface_active;
    theme.colors.list_active_border = palette.border_strong;

    palette
}

/// Checks freedesktop color-scheme / GTK settings; defaults to dark on error.
pub fn detect_system_dark_mode() -> bool {
    if let Ok(out) = run_capture(
        "gsettings",
        &["get", "org.gnome.desktop.interface", "color-scheme"],
    ) && out.success()
    {
        let lower = out.stdout.to_lowercase();
        if lower.contains("prefer-light") {
            return false;
        }
        if lower.contains("prefer-dark") {
            return true;
        }
    }
    true
}
