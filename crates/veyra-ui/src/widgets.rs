use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::{Icon, IconName, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use veyra_theme::VeyraPalette;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BtnTone {
    /// Quiet matte control (`Clear`, `Open folder`, `Manage`).
    Subtle,
    /// Borderless toolbar / inline ghost action (`Check updates`, `Apps`).
    Ghost,
    /// Refined translucent accent CTA (`Launch`, `Apply delta`, `Integrate`).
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
            p.accent_wash,
            p.accent_wash_hover,
            p.accent_wash,
            p.accent_border,
            p.accent,
            p.accent,
            p.accent_hover,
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
        .h(px(28.0))
        .px(px(11.0))
        .rounded(px(6.0))
        .bg(bg)
        .border_1()
        .border_color(border)
        .text_color(fg)
        .text_xs()
        .font_weight(FontWeight::MEDIUM)
        .flex()
        .items_center()
        .justify_center()
        .gap(px(6.0))
        .flex_shrink_0()
        .cursor_pointer()
        .hover(move |s| s.bg(hover_bg).border_color(hover_border).text_color(hover_fg))
        .active(move |s| s.bg(active_bg))
        .when_some(icon, |el, ic| el.child(Icon::new(ic).size(px(13.0))))
        .child(label.into())
}

/// Compact 24px quiet button for dense list rows and inline actions.
pub fn veyra_btn_sm(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    icon: Option<IconName>,
    tone: BtnTone,
    p: &VeyraPalette,
) -> Stateful<Div> {
    veyra_btn(id, label, icon, tone, p).h(px(24.0)).px(px(9.0))
}

/// Minimal 28x28 borderless icon button with subtle hover lift.
pub fn veyra_icon_btn(
    id: impl Into<ElementId>,
    icon: IconName,
    active: bool,
    p: &VeyraPalette,
) -> Stateful<Div> {
    let bg = if active {
        p.bg_selected
    } else {
        hsla(0., 0., 0., 0.)
    };
    let fg = if active {
        p.text_primary
    } else {
        p.text_muted
    };
    let hover_bg = p.bg_hover;
    let active_bg = p.bg_selected;
    let hover_fg = p.text_primary;

    div()
        .id(id)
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
        .child(Icon::new(icon).size(px(14.0)))
}

/// Slim, jewel-calibrated toggle switch (`30px x 16px`) inspired by Lycoris:
/// Hollow recessed OFF pill with crisp hairline border and silver knob;
/// deep jewel-toned ON track with luminous rim and crisp white knob.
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
        .w(px(30.0))
        .h(px(16.0))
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
                .size(px(10.0))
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
    let border = if focused {
        p.accent_border
    } else {
        p.border_control
    };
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

    let mut inner = Input::new(state)
        .appearance(false)
        .small()
        .cleanable(true)
        .h_full();
    if let Some(ic) = prefix_icon {
        inner = inner.prefix(Icon::new(ic).size(px(13.0)).text_color(icon_color));
    }

    div()
        .id(id)
        .w_full()
        .h(px(30.0))
        .rounded(px(6.0))
        .bg(bg)
        .border_1()
        .border_color(border)
        .flex()
        .items_center()
        .hover(move |s| s.bg(hover_bg).border_color(hover_border))
        .child(div().flex_1().h_full().min_w_0().child(inner))
}

/// Lycoris-style unified segmented control (`Simple | Split`, `Off | SSH | GPG`).
pub fn segmented_track(p: &VeyraPalette) -> Div {
    h_flex()
        .h(px(28.0))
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
        .h(px(22.0))
        .px(px(10.0))
        .rounded(px(5.0))
        .bg(bg)
        .border_1()
        .border_color(border)
        .flex()
        .items_center()
        .justify_center()
        .text_xs()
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
        .py(px(13.0))
        .border_b_1()
        .border_color(p.hairline)
        .justify_between()
        .items_center()
        .gap(px(24.0))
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
                        .text_xs()
                        .text_color(p.text_muted)
                        .child(description.into()),
                ),
        )
        .child(div().flex_shrink_0().child(control))
}

/// Subtle Title-Case section heading.
pub fn section_heading(title: impl Into<SharedString>, p: &VeyraPalette) -> Div {
    div()
        .text_xs()
        .font_weight(FontWeight::MEDIUM)
        .text_color(p.text_secondary)
        .pb(px(6.0))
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
        .text_size(px(10.5))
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

/// Refined 32-slot live telemetry sparkline with subtle vertical track guides and luminous live tip.
pub fn sparkline(values: &[f32], max_value: f32, bar_color: Hsla, height: f32) -> Div {
    const SLOTS: usize = 32;
    let cap = max_value.max(1.0);
    let mut row = h_flex()
        .w_full()
        .h(px(height))
        .items_end()
        .gap(px(2.5));

    let visible = &values[values.len().saturating_sub(SLOTS)..];
    let empty_prefix = SLOTS - visible.len();

    let mut track_bg = bar_color;
    track_bg.a = 0.045;

    let mut idle_tip = bar_color;
    idle_tip.a = 0.16;

    for _ in 0..empty_prefix {
        row = row.child(
            div()
                .flex_1()
                .h_full()
                .rounded(px(1.5))
                .bg(track_bg)
                .flex()
                .items_end()
                .child(div().w_full().h(px(2.0)).rounded(px(1.0)).bg(idle_tip)),
        );
    }

    let last_idx = visible.len().saturating_sub(1);
    for (idx, &v) in visible.iter().enumerate() {
        let frac = (v / cap).clamp(0.10, 1.0);
        let is_live = idx == last_idx;
        let mut c = bar_color;
        c.a = if is_live { 0.95 } else { 0.34 + 0.48 * frac };

        row = row.child(
            div()
                .flex_1()
                .h_full()
                .rounded(px(1.5))
                .bg(track_bg)
                .flex()
                .items_end()
                .child(
                    div()
                        .w_full()
                        .h(px((height * frac).max(3.5)))
                        .rounded(px(1.5))
                        .bg(c),
                ),
        );
    }
    row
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
        .text_xs()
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
        .py(px(7.0))
        .border_b_1()
        .border_color(p.hairline)
        .child(div().text_xs().text_color(p.text_muted).child(label.into()))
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
        .gap(px(5.0))
        .child(
            div()
                .text_sm()
                .font_weight(FontWeight::MEDIUM)
                .text_color(p.text_primary)
                .child(title.into()),
        )
        .child(
            div()
                .text_xs()
                .text_color(p.text_muted)
                .child(subtitle.into()),
        )
}
