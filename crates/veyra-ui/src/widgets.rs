use gpui_kit::component::{Icon, IconName, h_flex, v_flex};
use gpui_kit::*;
use veyra_theme::VeyraPalette;

/// Subtle Obsidian / Paper card container with 1px hairline border.
pub fn card(p: &VeyraPalette, pad: f32) -> Div {
    div()
        .rounded(px(10.0))
        .bg(p.surface)
        .border_1()
        .border_color(p.border_subtle)
        .p(px(pad))
}

/// Compact pill badge with soft translucent tint and crisp foreground.
pub fn pill(label: impl Into<SharedString>, bg: Hsla, fg: Hsla) -> Div {
    div()
        .px(px(7.0))
        .py(px(2.0))
        .rounded(px(5.0))
        .bg(bg)
        .text_color(fg)
        .text_xs()
        .font_weight(FontWeight::MEDIUM)
        .child(label.into())
}

/// Keyboard shortcut keycap (e.g. `Ctrl K`).
pub fn keycap(label: impl Into<SharedString>, p: &VeyraPalette) -> Div {
    div()
        .px(px(6.0))
        .py(px(2.0))
        .rounded(px(4.0))
        .bg(p.surface_elevated)
        .border_1()
        .border_color(p.border_subtle)
        .text_color(p.text_muted)
        .text_xs()
        .child(label.into())
}

/// Crisp horizontal usage progress bar with rounded track and fill.
pub fn progress_bar(percent: f32, fill_color: Hsla, p: &VeyraPalette, height: f32) -> Div {
    let pct = percent.clamp(0.0, 100.0);
    div()
        .w_full()
        .h(px(height))
        .rounded(px(height / 2.0))
        .bg(p.surface_active)
        .overflow_hidden()
        .child(
            div()
                .h_full()
                .w(relative(pct / 100.0))
                .rounded(px(height / 2.0))
                .bg(fill_color),
        )
}

/// GPU-accelerated live sparkline bar chart with fixed 32-slot timeline.
pub fn sparkline(values: &[f32], max_value: f32, bar_color: Hsla, height: f32) -> Div {
    const SLOTS: usize = 32;
    let cap = max_value.max(1.0);
    let mut row = h_flex()
        .w_full()
        .h(px(height))
        .items_end()
        .gap(px(2.0));

    let count = values.len().min(SLOTS);
    let empty_prefix = SLOTS - count;

    let mut idle_color = bar_color;
    idle_color.a = 0.14;
    for _ in 0..empty_prefix {
        row = row.child(
            div()
                .flex_1()
                .h(px(2.0))
                .rounded_t(px(1.5))
                .bg(idle_color),
        );
    }

    for &v in &values[values.len().saturating_sub(SLOTS)..] {
        let frac = (v / cap).clamp(0.06, 1.0);
        let mut color = bar_color;
        color.a = 0.40 + 0.60 * frac;
        row = row.child(
            div()
                .flex_1()
                .h(px((height * frac).max(3.0)))
                .rounded_t(px(2.0))
                .bg(color),
        );
    }
    row
}

/// Quiet uppercase section label used in the sidebar and settings panes.
pub fn section_eyebrow(label: impl Into<SharedString>, p: &VeyraPalette) -> Div {
    div()
        .text_xs()
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(p.text_muted)
        .child(label.into())
}

/// Clean empty-state block.
pub fn empty_state(
    icon: IconName,
    title: impl Into<SharedString>,
    subtitle: impl Into<SharedString>,
    p: &VeyraPalette,
) -> Div {
    v_flex()
        .w_full()
        .py(px(48.0))
        .items_center()
        .justify_center()
        .gap(px(8.0))
        .child(
            div()
                .size(px(40.0))
                .rounded(px(10.0))
                .bg(p.surface_elevated)
                .border_1()
                .border_color(p.border_subtle)
                .flex()
                .items_center()
                .justify_center()
                .child(Icon::new(icon).size(px(18.0)).text_color(p.text_muted)),
        )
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

/// Subtle key-value metadata row for inspector drawers.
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
        .py(px(4.0))
        .border_b_1()
        .border_color(p.border_subtle)
        .child(div().text_xs().text_color(p.text_muted).child(label.into()))
        .child(val)
}

/// Compact clickable filter chip.
pub fn filter_chip(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    active: bool,
    p: &VeyraPalette,
) -> Stateful<Div> {
    let bg = if active { p.surface_active } else { p.surface };
    let fg = if active { p.text_primary } else { p.text_secondary };
    let border = if active {
        p.border_strong
    } else {
        p.border_subtle
    };

    div()
        .id(id)
        .px(px(10.0))
        .py(px(4.0))
        .rounded(px(6.0))
        .bg(bg)
        .border_1()
        .border_color(border)
        .text_xs()
        .font_weight(if active {
            FontWeight::MEDIUM
        } else {
            FontWeight::NORMAL
        })
        .text_color(fg)
        .cursor_pointer()
        .hover(|s| s.bg(p.surface_hover))
        .child(label.into())
}
