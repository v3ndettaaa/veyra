use gpui_kit::component::{Theme, ThemeMode};
use gpui_kit::{App, Hsla, SharedString, Window, WindowBackgroundAppearance, hsla, px, rgb, rgba};
use veyra_core::{AccentPreset, AppearanceConfig, ThemePreference, run_capture};

/// Calibrated Neutral Obsidian Dark & Paper Light design tokens for Veyra.
/// Built for quiet architectural layering: deep matte neutral surfaces, whisper 1px hairlines,
/// and tactile 3-state control surfaces without visual box clutter.
#[derive(Debug, Clone, Copy)]
pub struct VeyraPalette {
    pub is_dark: bool,

    // Architectural surfaces
    pub bg_canvas: Hsla,
    pub bg_chrome: Hsla,
    pub bg_secondary: Hsla,
    pub bg_surface: Hsla,
    pub bg_elevated: Hsla,

    // Control surfaces (buttons, segments, inputs, switches)
    pub bg_control: Hsla,
    pub bg_control_hover: Hsla,
    pub bg_control_active: Hsla,
    pub bg_segment_track: Hsla,
    pub bg_segment_active: Hsla,
    pub bg_input: Hsla,

    // Interactive row fills
    pub bg_hover: Hsla,
    pub bg_selected: Hsla,

    // Hairlines & control borders
    pub hairline: Hsla,
    pub border_control: Hsla,
    pub border_control_hover: Hsla,

    // Typography hierarchy
    pub text_primary: Hsla,
    pub text_secondary: Hsla,
    pub text_muted: Hsla,
    pub text_faint: Hsla,

    // Accent & washes
    pub accent: Hsla,
    pub accent_hover: Hsla,
    pub accent_wash: Hsla,
    pub accent_wash_hover: Hsla,
    pub accent_border: Hsla,
    pub accent_fg: Hsla,

    // Restrained semantic tones
    pub success: Hsla,
    pub success_wash: Hsla,
    pub warning: Hsla,
    pub warning_wash: Hsla,
    pub danger: Hsla,
    pub danger_wash: Hsla,
    pub info: Hsla,
    pub info_wash: Hsla,
    pub network: Hsla,
}

impl VeyraPalette {
    pub fn from_config(cfg: &AppearanceConfig) -> Self {
        let is_dark = match cfg.theme {
            ThemePreference::Dark => true,
            ThemePreference::Light => false,
            ThemePreference::System => detect_system_dark_mode(),
        };

        let alpha = if cfg.translucent {
            cfg.opacity.clamp(0.72, 1.0)
        } else {
            1.0
        };

        let (accent, accent_hover, accent_fg) = accent_colors(cfg.accent, is_dark);

        let mut accent_wash = accent;
        accent_wash.a = if is_dark { 0.16 } else { 0.11 };
        let mut accent_wash_hover = accent;
        accent_wash_hover.a = if is_dark { 0.23 } else { 0.16 };
        let mut accent_border = accent;
        accent_border.a = if is_dark { 0.38 } else { 0.32 };

        if is_dark {
            let mut bg_canvas: Hsla = rgb(0x0E0F10).into();
            bg_canvas.a = alpha;

            let mut bg_chrome: Hsla = rgb(0x181919).into();
            bg_chrome.a = (alpha + 0.02).min(1.0);

            let mut bg_secondary: Hsla = rgb(0x121314).into();
            bg_secondary.a = alpha;

            let mut bg_surface: Hsla = rgb(0x191B1C).into();
            bg_surface.a = if cfg.translucent { 0.90 } else { 1.0 };

            let mut bg_elevated: Hsla = rgb(0x202223).into();
            bg_elevated.a = if cfg.translucent { 0.96 } else { 1.0 };

            Self {
                is_dark: true,
                bg_canvas,
                bg_chrome,
                bg_secondary,
                bg_surface,
                bg_elevated,
                bg_control: rgb(0x232526).into(),
                bg_control_hover: rgb(0x303334).into(),
                bg_control_active: rgb(0x1C1D1E).into(),
                bg_segment_track: rgb(0x191A1B).into(),
                bg_segment_active: rgb(0x323435).into(),
                bg_input: rgb(0x1A1C1D).into(),
                bg_hover: rgba(0xFFFFFF0B).into(),
                bg_selected: rgba(0xFFFFFF13).into(),
                hairline: rgba(0xFFFFFF14).into(),
                border_control: rgba(0xFFFFFF16).into(),
                border_control_hover: rgba(0xFFFFFF29).into(),
                text_primary: rgb(0xF1F2F1).into(),
                text_secondary: rgb(0xBCBFC1).into(),
                text_muted: rgb(0x92989C).into(),
                text_faint: rgb(0x787F82).into(),
                accent,
                accent_hover,
                accent_wash,
                accent_wash_hover,
                accent_border,
                accent_fg,
                success: rgb(0x34D399).into(),
                success_wash: rgba(0x34D3991C).into(),
                warning: rgb(0xE8B870).into(),
                warning_wash: rgba(0xE8B87018).into(),
                danger: rgb(0xF87171).into(),
                danger_wash: rgba(0xF871711E).into(),
                info: rgb(0x8AB4F8).into(),
                info_wash: rgba(0x8AB4F81C).into(),
                network: rgb(0xB49AF2).into(),
            }
        } else {
            // Crisp porcelain Paper Light (always opaque so dark desktop wallpapers never muddy it)
            let bg_canvas: Hsla = rgb(0xFDFDFD).into();
            let bg_chrome: Hsla = rgb(0xEFF1F1).into();
            let bg_secondary: Hsla = rgb(0xF6F7F7).into();

            Self {
                is_dark: false,
                bg_canvas,
                bg_chrome,
                bg_secondary,
                bg_surface: rgb(0xF5F5F7).into(),
                bg_elevated: rgb(0xFFFFFF).into(),
                bg_control: rgb(0xFFFFFF).into(),
                bg_control_hover: rgb(0xF4F4F6).into(),
                bg_control_active: rgb(0xEAEAEF).into(),
                bg_segment_track: rgb(0xECECF0).into(),
                bg_segment_active: rgb(0xFFFFFF).into(),
                bg_input: rgb(0xFFFFFF).into(),
                bg_hover: rgba(0x00000008).into(),
                bg_selected: rgba(0x00000010).into(),
                hairline: rgba(0x00000012).into(),
                border_control: rgba(0x0000001A).into(),
                border_control_hover: rgba(0x00000030).into(),
                text_primary: rgb(0x141418).into(),
                text_secondary: rgb(0x555560).into(),
                text_muted: rgb(0x61686D).into(),
                text_faint: rgb(0x73797D).into(),
                accent,
                accent_hover,
                accent_wash,
                accent_wash_hover,
                accent_border,
                accent_fg,
                success: rgb(0x137043).into(),
                success_wash: rgba(0x16A34A18).into(),
                warning: rgb(0x915506).into(),
                warning_wash: rgba(0xCA8A0418).into(),
                danger: rgb(0xDC2626).into(),
                danger_wash: rgba(0xDC262618).into(),
                info: rgb(0x2563EB).into(),
                info_wash: rgba(0x2563EB18).into(),
                network: rgb(0x7653B4).into(),
            }
        }
    }
}

pub fn accent_swatch_color(preset: AccentPreset) -> Hsla {
    accent_colors(preset, true).0
}

fn accent_colors(preset: AccentPreset, is_dark: bool) -> (Hsla, Hsla, Hsla) {
    match (preset, is_dark) {
        (AccentPreset::Teal, true) => (rgb(0x56D5BF).into(), rgb(0x75E1CD).into(), rgb(0x082521).into()),
        (AccentPreset::Teal, false) => (rgb(0x006D61).into(), rgb(0x005B53).into(), rgb(0xFFFFFF).into()),
        (AccentPreset::Slate, true) => (rgb(0x94A3B8).into(), rgb(0xB0BEC5).into(), rgb(0x0B0B0E).into()),
        (AccentPreset::Slate, false) => (rgb(0x475569).into(), rgb(0x334155).into(), rgb(0xFFFFFF).into()),
        (AccentPreset::Violet, true) => (rgb(0xA78BFA).into(), rgb(0xBBA4FC).into(), rgb(0x0D0B14).into()),
        (AccentPreset::Violet, false) => (rgb(0x7C3AED).into(), rgb(0x6D28D9).into(), rgb(0xFFFFFF).into()),
        (AccentPreset::Sky, true) => (rgb(0x38BDF8).into(), rgb(0x5CCBF9).into(), rgb(0x08131A).into()),
        (AccentPreset::Sky, false) => (rgb(0x0369A1).into(), rgb(0x075985).into(), rgb(0xFFFFFF).into()),
        (AccentPreset::Emerald, true) => (rgb(0x34D399).into(), rgb(0x4FE0AB).into(), rgb(0x071712).into()),
        (AccentPreset::Emerald, false) => (rgb(0x047354).into(), rgb(0x065F46).into(), rgb(0xFFFFFF).into()),
        (AccentPreset::Amber, true) => (rgb(0xF59E0B).into(), rgb(0xFBBF24).into(), rgb(0x1A1305).into()),
        (AccentPreset::Amber, false) => (rgb(0x9D4A09).into(), rgb(0x853D06).into(), rgb(0xFFFFFF).into()),
        (AccentPreset::Rose, true) => (rgb(0xFB7185).into(), rgb(0xFD8D9D).into(), rgb(0x1A0A0E).into()),
        (AccentPreset::Rose, false) => (rgb(0xBE123C).into(), rgb(0x9F1239).into(), rgb(0xFFFFFF).into()),
        (AccentPreset::Mono, true) => (rgb(0xDCDCE2).into(), rgb(0xEFEFF4).into(), rgb(0x0B0B0E).into()),
        (AccentPreset::Mono, false) => (rgb(0x18181B).into(), rgb(0x27272A).into(), rgb(0xFFFFFF).into()),
    }
}

/// Applies Veyra's theme, palette, and font configuration onto `gpui-kit`'s global `Theme`
/// so inputs and native controls match Veyra's bespoke surfaces seamlessly.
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

    if let Some(window) = window.as_deref() {
        window.set_background_appearance(if palette.bg_canvas.a < 1.0 {
            WindowBackgroundAppearance::Blurred
        } else {
            WindowBackgroundAppearance::Opaque
        });
    }
    Theme::change(mode, window, cx);

    let theme = Theme::global_mut(cx);
    theme.font_family = SharedString::from(resolved_ui_font.to_string());
    // GPUI uses this as 1rem. Our body text is text_sm (7/8 rem).
    theme.font_size = px(cfg.font_size * 8.0 / 7.0);
    theme.mono_font_family = SharedString::from(resolved_mono_font.to_string());
    theme.mono_font_size = px(cfg.mono_font_size);
    theme.radius = px(6.0);
    theme.radius_lg = px(8.0);
    theme.shadow = false;

    theme.colors.background = palette.bg_input;
    theme.colors.foreground = palette.text_primary;
    theme.colors.border = palette.hairline;
    theme.colors.muted = palette.bg_surface;
    theme.colors.muted_foreground = palette.text_muted;
    theme.colors.secondary = palette.bg_control;
    theme.colors.secondary_hover = palette.bg_control_hover;
    theme.colors.secondary_active = palette.bg_control_active;
    theme.colors.secondary_foreground = palette.text_primary;
    theme.colors.primary = palette.accent;
    theme.colors.primary_foreground = palette.accent_fg;
    theme.colors.accent = palette.bg_hover;
    theme.colors.accent_foreground = palette.text_primary;
    theme.colors.sidebar = palette.bg_chrome;
    theme.colors.sidebar_border = palette.hairline;
    theme.colors.sidebar_foreground = palette.text_primary;
    theme.colors.sidebar_accent = palette.bg_selected;
    theme.colors.sidebar_accent_foreground = palette.text_primary;
    theme.colors.popover = palette.bg_elevated;
    theme.colors.popover_foreground = palette.text_primary;
    theme.colors.input = palette.border_control;
    theme.colors.ring = palette.accent_border;
    theme.colors.title_bar = palette.bg_chrome;
    theme.colors.title_bar_border = palette.hairline;
    theme.colors.list = hsla(0.0, 0.0, 0.0, 0.0);
    theme.colors.list_hover = palette.bg_hover;
    theme.colors.list_active = palette.bg_selected;
    theme.colors.list_active_border = palette.border_control;
    theme.colors.slider_bar = palette.accent;
    theme.colors.slider_thumb = if palette.is_dark {
        rgb(0xF6F6FA).into()
    } else {
        rgb(0xFFFFFF).into()
    };

    palette
}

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

#[cfg(test)]
mod tests {
    use super::*;

    fn luminance(color: Hsla) -> f32 {
        let c = color.to_rgb();
        let linear = |v: f32| {
            if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
        };
        0.2126 * linear(c.r) + 0.7152 * linear(c.g) + 0.0722 * linear(c.b)
    }

    #[test]
    fn body_and_action_text_have_readable_contrast() {
        for theme in [ThemePreference::Dark, ThemePreference::Light] {
            for accent in AccentPreset::ALL {
                let p = VeyraPalette::from_config(&AppearanceConfig {
                    theme,
                    accent,
                    translucent: false,
                    ..Default::default()
                });
                for (text, surface) in [
                    (p.text_primary, p.bg_canvas),
                    (p.text_secondary, p.bg_chrome),
                    (p.text_muted, p.bg_input),
                    (p.accent_fg, p.accent),
                    (p.accent_fg, p.accent_hover),
                ] {
                    let a = luminance(text);
                    let b = luminance(surface);
                    let ratio = (a.max(b) + 0.05) / (a.min(b) + 0.05);
                    assert!(ratio >= 4.5, "{theme:?} {accent:?}: {ratio}");
                }
            }
        }
    }
}
