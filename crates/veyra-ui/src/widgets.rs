use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{Icon, IconName, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use std::path::Path;
use veyra_theme::VeyraPalette;

/// Keep enough room for the inspector at the minimum window width.
pub fn split_widths(window: &Window) -> (f32, f32) {
    let width = f32::from(window.viewport_size().width);
    (
        (width * 0.3).clamp(300., 400.),
        if width < 1080. { 18. } else { 36. },
    )
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BtnTone {
    /// Quiet matte control (`Clear`, `Open folder`, `Manage`).
    Subtle,
    /// Borderless toolbar / inline ghost action (`Check updates`, `Apps`).
    Ghost,
    /// Primary action (`Launch`, `Apply delta`, `Integrate`).
    Accent,
    /// Calm at rest, gentle crimson wash only on hover (`Uninstall`, `Kill`).
    Danger,
}

/// Precision 3-state button where BOTH icon and label respond cleanly on hover & press.
pub fn veyra_btn(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    icon: Option<IconName>,
    tone: BtnTone,
    p: &VeyraPalette,
) -> Stateful<Div> {
    let (bg, hover_bg, active_bg, border, hover_border, fg, hover_fg) = match tone {
        BtnTone::Subtle => (
            p.bg_control,
            p.bg_control_hover,
            p.bg_control_active,
            p.border_control,
            p.border_control_hover,
            p.text_primary,
            p.text_primary,
        ),
        BtnTone::Ghost => (
            hsla(0., 0., 0., 0.),
            p.bg_hover,
            p.bg_selected,
            hsla(0., 0., 0., 0.),
            hsla(0., 0., 0., 0.),
            p.text_secondary,
            p.text_primary,
        ),
        BtnTone::Accent => (
            p.accent,
            p.accent_hover,
            p.accent,
            p.accent,
            p.accent_hover,
            p.accent_fg,
            p.accent_fg,
        ),
        BtnTone::Danger => (
            p.bg_control,
            p.danger_wash,
            p.danger_wash,
            p.border_control,
            p.danger,
            p.text_secondary,
            p.danger,
        ),
    };

    div()
        .id(id)
        .role(Role::Button)
        .h(px(30.0))
        .px(px(11.0))
        .rounded(px(6.0))
        .bg(bg)
        .border_1()
        .border_color(border)
        .text_color(fg)
        .text_size(rems(0.82))
        .whitespace_nowrap()
        .font_weight(FontWeight::MEDIUM)
        .flex()
        .items_center()
        .justify_center()
        .gap(px(6.0))
        .flex_shrink_0()
        .cursor_pointer()
        .hover(move |s| {
            s.bg(hover_bg)
                .border_color(hover_border)
                .text_color(hover_fg)
        })
        .active(move |s| s.bg(active_bg))
        .when_some(icon, |el, ic| el.child(Icon::new(ic).size(px(14.0))))
        .child(label.into())
}

/// Compact button for dense list rows and inline actions.
pub fn veyra_btn_sm(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    icon: Option<IconName>,
    tone: BtnTone,
    p: &VeyraPalette,
) -> Stateful<Div> {
    veyra_btn(id, label, icon, tone, p)
        .h(px(26.0))
        .px(px(9.0))
        .text_xs()
}

/// Minimal 28x28 borderless icon button with subtle hover lift.
pub fn veyra_icon_btn(
    id: impl Into<ElementId>,
    icon: IconName,
    hint: &'static str,
    active: bool,
    p: &VeyraPalette,
) -> Stateful<Div> {
    let bg = if active {
        p.bg_selected
    } else {
        hsla(0., 0., 0., 0.)
    };
    let fg = if active { p.text_primary } else { p.text_muted };
    let hover_bg = p.bg_hover;
    let active_bg = p.bg_selected;
    let hover_fg = p.text_primary;

    div()
        .id(id)
        .role(Role::Button)
        .aria_label(hint)
        .tooltip(move |window, cx| Tooltip::new(hint).build(window, cx))
        .size(px(28.0))
        .rounded(px(6.0))
        .bg(bg)
        .flex()
        .items_center()
        .justify_center()
        .flex_shrink_0()
        .cursor_pointer()
        .text_color(fg)
        .hover(move |s| s.bg(hover_bg).text_color(hover_fg))
        .active(move |s| s.bg(active_bg))
        .child(Icon::new(icon).size(px(16.0)))
}

/// Toggle with a high-contrast thumb on both light and dark surfaces.
pub fn veyra_toggle(id: impl Into<ElementId>, checked: bool, p: &VeyraPalette) -> Stateful<Div> {
    // Deepen bright/pastel accents on dark mode so the ON pill looks sleek & refined, never cartoonish.
    let on_track = if p.is_dark {
        let mut c = p.accent;
        if c.s < 0.12 {
            // Mono / Slate neutral presets
            c.l = 0.42;
        } else {
            c.l = (c.l * 0.64).clamp(0.29, 0.43);
            c.s = (c.s * 0.85).clamp(0.25, 0.72);
        }
        c
    } else {
        p.accent
    };
    let on_track_hover = if p.is_dark {
        let mut c = on_track;
        c.l = (c.l + 0.08).min(0.56);
        c
    } else {
        p.accent_hover
    };
    let on_border: Hsla = if p.is_dark {
        let mut b = p.accent;
        b.a = 0.52;
        b
    } else {
        p.accent
    };
    let on_hover_border: Hsla = if p.is_dark {
        let mut b = p.accent;
        b.a = 0.78;
        b
    } else {
        p.accent_hover
    };

    let off_bg: Hsla = if p.is_dark {
        rgba(0xFFFFFF07).into()
    } else {
        rgba(0x00000008).into()
    };
    let off_hover_bg: Hsla = if p.is_dark {
        rgba(0xFFFFFF12).into()
    } else {
        rgba(0x00000012).into()
    };
    let off_border: Hsla = if p.is_dark {
        rgba(0xFFFFFF2E).into()
    } else {
        rgba(0x00000028).into()
    };
    let off_hover_border: Hsla = if p.is_dark {
        rgba(0xFFFFFF4A).into()
    } else {
        rgba(0x00000044).into()
    };

    let track_bg = if checked { on_track } else { off_bg };
    let track_hover = if checked {
        on_track_hover
    } else {
        off_hover_bg
    };
    let track_border = if checked { on_border } else { off_border };
    let track_hover_border = if checked {
        on_hover_border
    } else {
        off_hover_border
    };

    let knob_bg: Hsla = if checked {
        rgb(0xF6F6F9).into()
    } else if p.is_dark {
        rgb(0xA6A6B0).into()
    } else {
        rgb(0x6E6E78).into()
    };

    div()
        .id(id)
        .role(Role::Switch)
        .aria_toggled(if checked {
            Toggled::True
        } else {
            Toggled::False
        })
        .w(px(32.0))
        .h(px(18.0))
        .px(px(2.0))
        .rounded_full()
        .bg(track_bg)
        .border_1()
        .border_color(track_border)
        .flex()
        .items_center()
        .when(checked, |d| d.justify_end())
        .when(!checked, |d| d.justify_start())
        .flex_shrink_0()
        .cursor_pointer()
        .hover(move |s| s.bg(track_hover).border_color(track_hover_border))
        .child(
            div()
                .size(px(12.0))
                .rounded_full()
                .bg(knob_bg)
                .when(checked, |k| k.shadow_xs()),
        )
}

/// Bespoke hover- and focus-aware recessed text input wrapper (replaces gpui-kit's static default border).
pub fn veyra_input(
    id: impl Into<ElementId>,
    state: &Entity<InputState>,
    prefix_icon: Option<IconName>,
    window: &Window,
    cx: &App,
    p: &VeyraPalette,
) -> Stateful<Div> {
    let focused = state.read(cx).focus_handle(cx).is_focused(window);
    let bg = if focused { p.bg_surface } else { p.bg_input };
    let hover_bg = if focused { p.bg_surface } else { p.bg_control };
    let border = if focused { p.accent } else { p.border_control };
    let hover_border = if focused {
        p.accent
    } else {
        p.border_control_hover
    };
    let icon_color = if focused {
        p.text_secondary
    } else {
        p.text_muted
    };

    let mut inner = Input::new(state).appearance(false).small().cleanable(true);
    if let Some(ic) = prefix_icon {
        inner = inner.prefix(Icon::new(ic).size(px(13.0)).text_color(icon_color));
    }

    div()
        .id(id)
        .w_full()
        .h(px(32.0))
        .flex_shrink_0()
        .rounded(px(6.0))
        .bg(bg)
        .border_1()
        .border_color(border)
        .flex()
        .items_center()
        .hover(move |s| s.bg(hover_bg).border_color(hover_border))
        .child(div().flex_1().min_w_0().child(inner))
}

/// Lycoris-style unified segmented control (`Simple | Split`, `Off | SSH | GPG`).
pub fn segmented_track(p: &VeyraPalette) -> Div {
    h_flex()
        .h(px(30.0))
        .p(px(2.0))
        .rounded(px(7.0))
        .bg(p.bg_segment_track)
        .border_1()
        .border_color(p.hairline)
        .items_center()
        .gap(px(2.0))
        .flex_shrink_0()
}

pub fn segment_item(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    selected: bool,
    p: &VeyraPalette,
) -> Stateful<Div> {
    let bg = if selected {
        p.bg_segment_active
    } else {
        hsla(0., 0., 0., 0.)
    };
    let border = if selected {
        p.border_control
    } else {
        hsla(0., 0., 0., 0.)
    };
    let fg = if selected {
        p.text_primary
    } else {
        p.text_secondary
    };
    let hover_bg = if selected {
        p.bg_segment_active
    } else {
        p.bg_hover
    };
    let hover_fg = p.text_primary;

    div()
        .id(id)
        .role(Role::Button)
        .aria_selected(selected)
        .h(px(24.0))
        .px(px(10.0))
        .rounded(px(5.0))
        .bg(bg)
        .border_1()
        .border_color(border)
        .flex()
        .items_center()
        .justify_center()
        .text_xs()
        .whitespace_nowrap()
        .font_weight(if selected {
            FontWeight::MEDIUM
        } else {
            FontWeight::NORMAL
        })
        .text_color(fg)
        .cursor_pointer()
        .hover(move |s| s.bg(hover_bg).text_color(hover_fg))
        .child(label.into())
}

/// Open, airy Lycoris Settings row separated only by a whisper-thin 1px bottom hairline.
pub fn setting_row(
    title: impl Into<SharedString>,
    description: impl Into<SharedString>,
    control: impl IntoElement,
    p: &VeyraPalette,
) -> Div {
    h_flex()
        .w_full()
        .py(px(11.0))
        .border_b_1()
        .border_color(p.hairline)
        .justify_between()
        .items_center()
        .gap(px(16.0))
        .child(
            v_flex()
                .flex_1()
                .min_w_0()
                .gap(px(2.0))
                .child(
                    div()
                        .text_sm()
                        .text_color(p.text_primary)
                        .child(title.into()),
                )
                .child(
                    div()
                        .text_size(rems(0.81))
                        .text_color(p.text_muted)
                        .child(description.into()),
                ),
        )
        .child(div().flex_shrink_0().child(control))
}

pub fn section_heading(title: impl Into<SharedString>, p: &VeyraPalette) -> Div {
    div()
        .text_size(rems(0.94))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(p.text_primary)
        .pb(px(4.0))
        .child(title.into())
}

/// Individual crisp keycap (`Ctrl`, `K`, `R`).
pub fn keycap(label: impl Into<SharedString>, p: &VeyraPalette) -> Div {
    div()
        .h(px(18.0))
        .min_w(px(18.0))
        .px(px(5.0))
        .rounded(px(4.0))
        .bg(p.bg_control)
        .border_1()
        .border_color(p.hairline)
        .flex()
        .items_center()
        .justify_center()
        .text_color(p.text_muted)
        .text_size(px(11.0))
        .child(label.into())
}

/// Paired shortcut keycaps (`Ctrl` + `K`).
pub fn keycap_pair(a: &'static str, b: &'static str, p: &VeyraPalette) -> Div {
    h_flex()
        .gap(px(3.0))
        .items_center()
        .child(keycap(a, p))
        .child(keycap(b, p))
}

/// Quiet 6px status indicator dot.
pub fn status_dot(color: Hsla) -> Div {
    div().size(px(6.0)).rounded_full().bg(color).flex_shrink_0()
}

/// Whisper-quiet tag pill (refined translucent tint, small 4px radius).
pub fn tag(label: impl Into<SharedString>, bg: Hsla, fg: Hsla) -> Div {
    div()
        .px(px(6.0))
        .py(px(1.5))
        .rounded(px(4.0))
        .bg(bg)
        .text_color(fg)
        .text_size(px(11.0))
        .font_weight(FontWeight::MEDIUM)
        .flex_shrink_0()
        .child(label.into())
}

/// Razor-thin horizontal progress / level bar (`3px` or `4px` height).
pub fn hairline_bar(percent: f32, fill: Hsla, p: &VeyraPalette, height: f32) -> Div {
    let pct = percent.clamp(0.0, 100.0);
    div()
        .w_full()
        .h(px(height))
        .rounded_full()
        .bg(p.bg_selected)
        .overflow_hidden()
        .child(
            div()
                .h_full()
                .w(relative(pct / 100.0))
                .rounded_full()
                .bg(fill),
        )
}

/// Fit the observed samples to the plot, keeping the newest sample at the right edge.
pub fn sparkline(values: &[f32], max_value: f32, color: Hsla, height: f32) -> Div {
    let cap = max_value.max(1.0);
    let values = values.to_vec();
    div().w_full().h(px(height)).child(
        canvas(
            |_, _, _| (),
            move |bounds, _, window, _| {
                if values.is_empty() || bounds.size.width <= px(10.) {
                    return;
                }
                let bottom = bounds.bottom() - px(4.);
                let right = bounds.right() - px(4.);
                let step =
                    (bounds.size.width - px(5.)) / values.len().saturating_sub(1).max(1) as f32;
                let sample = |i: usize| {
                    point(
                        right - step * (values.len() - 1 - i) as f32,
                        bottom - (bounds.size.height - px(8.)) * (values[i] / cap).clamp(0., 1.),
                    )
                };
                let mut area = PathBuilder::fill();
                let mut line = PathBuilder::stroke(px(1.75));
                let first = sample(0);
                area.move_to(point(first.x, bounds.bottom()));
                area.line_to(first);
                line.move_to(first);
                for i in 1..values.len() {
                    let a = sample(i - 1);
                    let b = sample(i);
                    let mid = (a.x + b.x) * 0.5;
                    for path in [&mut area, &mut line] {
                        path.cubic_bezier_to(b, point(mid, a.y), point(mid, b.y));
                    }
                }
                area.line_to(point(right, bounds.bottom()));
                area.close();
                if values.len() > 1 {
                    if let Ok(fill) = area.build() {
                        window.paint_path(
                            fill,
                            linear_gradient(
                                180.,
                                linear_color_stop(color.opacity(0.22), 0.),
                                linear_color_stop(color.opacity(0.01), 1.),
                            ),
                        );
                    }
                    if let Ok(stroke) = line.build() {
                        window.paint_path(stroke, color);
                    }
                }
                let tip = sample(values.len() - 1);
                let dot = Bounds::new(tip - point(px(2.75), px(2.75)), size(px(5.5), px(5.5)));
                window.paint_quad(fill(dot, color).corner_radii(px(3.)));
            },
        )
        .size_full(),
    )
}

/// Quiet metadata key-value row for Inspector panes.
pub fn meta_row(
    label: impl Into<SharedString>,
    value: impl Into<SharedString>,
    mono: bool,
    mono_font: &str,
    p: &VeyraPalette,
) -> Div {
    let mut val = div()
        .text_size(rems(0.82))
        .min_w_0()
        .text_color(p.text_primary)
        .truncate()
        .child(value.into());
    if mono {
        val = val.font_family(SharedString::from(mono_font.to_string()));
    }
    h_flex()
        .w_full()
        .justify_between()
        .items_center()
        .gap(px(12.0))
        .py(px(8.0))
        .border_b_1()
        .border_color(p.hairline)
        .child(
            div()
                .flex_shrink_0()
                .text_size(rems(0.82))
                .text_color(p.text_secondary)
                .child(label.into()),
        )
        .child(val)
}

/// Calm centered empty state.
pub fn empty_state(
    title: impl Into<SharedString>,
    subtitle: impl Into<SharedString>,
    p: &VeyraPalette,
) -> Div {
    v_flex()
        .w_full()
        .py(px(64.0))
        .items_center()
        .justify_center()
        .text_center()
        .gap(px(5.0))
        .child(
            div()
                .text_size(rems(1.0))
                .font_weight(FontWeight::MEDIUM)
                .text_color(p.text_primary)
                .child(title.into()),
        )
        .child(
            div()
                .text_size(rems(0.84))
                .max_w(px(360.))
                .text_color(p.text_muted)
                .child(subtitle.into()),
        )
}

/// Renders a real resolved desktop/AppImage icon (PNG/SVG/WebP) at `size_px`, falling back
/// gracefully to a calm obsidian monogram tile when no icon exists on disk.
pub fn app_icon_view(
    icon_path: Option<&Path>,
    fallback_name: &str,
    size_px: f32,
    p: &VeyraPalette,
) -> AnyElement {
    let radius = if size_px >= 36.0 { 10.0 } else { 5.0 };
    if let Some(path) = icon_path {
        return img(path.to_path_buf())
            .size(px(size_px))
            .rounded(px(radius))
            .object_fit(ObjectFit::Contain)
            .flex_shrink_0()
            .into_any_element();
    }

    let initial = fallback_name
        .chars()
        .find(|c| c.is_alphanumeric())
        .map(|c| c.to_ascii_uppercase().to_string())
        .unwrap_or_else(|| "•".to_string());
    let font_sz = (size_px * 0.48).clamp(10.0, 20.0);

    let tint = match initial.as_bytes()[0] % 4 {
        0 => p.accent,
        1 => p.info,
        2 => p.warning,
        _ => p.text_secondary,
    };
    div()
        .size(px(size_px))
        .rounded(px(radius))
        .bg(tint.opacity(0.13))
        .border_1()
        .border_color(tint.opacity(0.18))
        .flex()
        .items_center()
        .justify_center()
        .flex_shrink_0()
        .text_size(px(font_sz))
        .font_weight(FontWeight::MEDIUM)
        .text_color(tint)
        .child(initial)
        .into_any_element()
}

/// Renders Veyra's iconic brand emblem at exact 1:1 physical pixel density (no downscale blur)
/// framed by a single crisp GPU-antialiased subtle white rim border.
pub fn veyra_brand_icon(size_px: f32, scale_factor: f32, p: &VeyraPalette) -> Div {
    let hidpi = scale_factor > 1.25;
    let asset = if size_px <= 32.0 {
        if hidpi {
            "icons/veyra-mark-44.png"
        } else {
            "icons/veyra-mark-22.png"
        }
    } else if hidpi {
        "icons/veyra-mark-124.png"
    } else {
        "icons/veyra-mark-62.png"
    };
    let radius = if size_px <= 32.0 { 6.0 } else { 14.0 };
    let border: Hsla = if p.is_dark {
        rgba(0xFFFFFF42).into()
    } else {
        rgba(0x00000024).into()
    };

    div()
        .size(px(size_px))
        .rounded(px(radius))
        .bg(rgb(0x090A0C))
        .border_1()
        .border_color(border)
        .overflow_hidden()
        .flex_shrink_0()
        .flex()
        .items_center()
        .justify_center()
        .child(
            img(ImageSource::Resource(Resource::Embedded(asset.into())))
                .size_full()
                .rounded(px((radius - 1.0).max(0.0)))
                .object_fit(ObjectFit::Cover),
        )
}

/// Keep the layout stable while a background request is running.
pub fn loading_rows(label: &'static str, p: &VeyraPalette, reduced: bool) -> Div {
    let mut rows = v_flex().w_full().gap(px(16.));
    for width in [0.62, 0.8, 0.54, 0.7] {
        rows = rows.child(
            h_flex()
                .w_full()
                .gap(px(12.))
                .items_center()
                .child(div().size(px(32.)).rounded(px(9.)).bg(p.bg_selected))
                .child(
                    v_flex()
                        .flex_1()
                        .gap(px(6.))
                        .child(
                            div()
                                .w(relative(width))
                                .h(px(10.))
                                .rounded(px(4.))
                                .bg(p.bg_selected),
                        )
                        .child(
                            div()
                                .w(relative(width * 0.65))
                                .h(px(7.))
                                .rounded(px(3.))
                                .bg(p.bg_hover),
                        ),
                ),
        );
    }
    let body = if reduced {
        rows.into_any_element()
    } else {
        rows.with_animation(
            "loading-rows",
            Animation::new(std::time::Duration::from_millis(1400))
                .repeat_synced()
                .with_max_fps(24.),
            |el, t| el.opacity(0.72 - 0.28 * (t * std::f32::consts::TAU).cos()),
        )
        .into_any_element()
    };
    v_flex()
        .w_full()
        .p(px(16.))
        .gap(px(18.))
        .text_sm()
        .text_color(p.text_secondary)
        .child(h_flex().items_center().gap(px(8.))
            .when(!reduced, |row| row.child(gpui_kit::component::spinner::Spinner::new().color(p.accent)))
            .child(label))
        .child(body)
}
