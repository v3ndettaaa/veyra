use crate::shell::VeyraShell;
use crate::widgets::{card, filter_chip, pill};
use gpui_kit::component::input::Input;
use gpui_kit::component::switch::Switch;
use gpui_kit::component::{Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use veyra_core::{AccentPreset, ThemePreference, UiDensity, VeyraConfig};

pub fn render_settings(shell: &VeyraShell, cx: &mut Context<VeyraShell>) -> impl IntoElement {
    let p = &shell.palette;
    let pad = shell.config.appearance.density.card_padding();
    let gap = shell.config.appearance.density.section_gap();
    let mono = SharedString::from(shell.resolved_mono_font.clone());
    let cfg = &shell.config;

    let font_query = shell.font_search.read(cx).value().to_lowercase();
    let ui_fonts: Vec<String> = shell
        .system_fonts
        .all_families
        .iter()
        .filter(|f| font_query.is_empty() || f.to_lowercase().contains(&font_query))
        .take(36)
        .cloned()
        .collect();

    let mono_fonts: Vec<String> = shell
        .system_fonts
        .mono_families
        .iter()
        .filter(|f| font_query.is_empty() || f.to_lowercase().contains(&font_query))
        .take(24)
        .cloned()
        .collect();

    v_flex()
        .w_full()
        .gap(px(gap))
        // Theme & Surface appearance
        .child(
            card(p, pad).child(
                v_flex()
                    .gap(px(14.0))
                    .child(
                        v_flex()
                            .gap(px(2.0))
                            .child(
                                div()
                                    .text_sm()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(p.text_primary)
                                    .child("Appearance & Obsidian Glass"),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(p.text_muted)
                                    .child(format!(
                                        "Changes apply live and save automatically to {}",
                                        VeyraConfig::config_path().display()
                                    )),
                            ),
                    )
                    // Theme Mode
                    .child(
                        v_flex()
                            .gap(px(6.0))
                            .child(div().text_xs().text_color(p.text_secondary).child("Color Theme"))
                            .child(h_flex().gap(px(6.0)).children(ThemePreference::ALL.into_iter().map(
                                |pref| {
                                    filter_chip(
                                        SharedString::from(format!("thm-{}", pref.label())),
                                        pref.label(),
                                        cfg.appearance.theme == pref,
                                        p,
                                    )
                                    .on_click(cx.listener(move |this, _, window, cx| {
                                        this.set_theme_preference(pref, window, cx);
                                    }))
                                },
                            ))),
                    )
                    // Accent Preset
                    .child(
                        v_flex()
                            .gap(px(6.0))
                            .child(div().text_xs().text_color(p.text_secondary).child("Accent Color"))
                            .child(h_flex().gap(px(6.0)).flex_wrap().children(
                                AccentPreset::ALL.into_iter().map(|acc| {
                                    filter_chip(
                                        SharedString::from(format!("acc-{}", acc.label())),
                                        acc.label(),
                                        cfg.appearance.accent == acc,
                                        p,
                                    )
                                    .on_click(cx.listener(move |this, _, window, cx| {
                                        this.set_accent(acc, window, cx);
                                    }))
                                }),
                            )),
                    )
                    // Density
                    .child(
                        v_flex()
                            .gap(px(6.0))
                            .child(div().text_xs().text_color(p.text_secondary).child("Layout Density"))
                            .child(h_flex().gap(px(6.0)).children(UiDensity::ALL.into_iter().map(
                                |dens| {
                                    filter_chip(
                                        SharedString::from(format!("dens-{}", dens.label())),
                                        dens.label(),
                                        cfg.appearance.density == dens,
                                        p,
                                    )
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.set_density(dens, cx);
                                    }))
                                },
                            ))),
                    )
                    // Translucent frosted glass toggle + Opacity
                    .child(
                        h_flex()
                            .justify_between()
                            .items_center()
                            .child(
                                v_flex()
                                    .child(
                                        div()
                                            .text_xs()
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(p.text_primary)
                                            .child("Translucent Glass Surface"),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(p.text_muted)
                                            .child("Allows Wayland / Hyprland blur to shine softly behind the dark canvas"),
                                    ),
                            )
                            .child(
                                Switch::new("set-translucency")
                                    .checked(cfg.appearance.translucent)
                                    .on_click(cx.listener(|this, checked, window, cx| {
                                        this.set_translucent(*checked, window, cx);
                                    })),
                            ),
                    )
                    .when(cfg.appearance.translucent, |el| {
                        el.child(
                            h_flex()
                                .gap(px(6.0))
                                .items_center()
                                .child(div().text_xs().text_color(p.text_secondary).child("Surface Opacity:"))
                                .children([0.78f32, 0.85, 0.90, 0.95, 1.0].into_iter().map(|op| {
                                    filter_chip(
                                        SharedString::from(format!("op-{}", (op * 100.0) as u32)),
                                        format!("{}%", (op * 100.0) as u32),
                                        (cfg.appearance.opacity - op).abs() < 0.03,
                                        p,
                                    )
                                    .on_click(cx.listener(move |this, _, window, cx| {
                                        this.set_opacity(op, window, cx);
                                    }))
                                })),
                        )
                    }),
            ),
        )
        // Typography & Live System Font Picker
        .child(
            card(p, pad).child(
                v_flex()
                    .gap(px(12.0))
                    .child(
                        h_flex()
                            .justify_between()
                            .items_center()
                            .child(
                                v_flex()
                                    .gap(px(2.0))
                                    .child(
                                        div()
                                            .text_sm()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(p.text_primary)
                                            .child("Typography & System Font Picker"),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(p.text_muted)
                                            .child(format!(
                                                "{} system font families detected via Fontconfig · Active UI: {} · Mono: {}",
                                                shell.system_fonts.all_families.len(),
                                                shell.resolved_ui_font,
                                                shell.resolved_mono_font
                                            )),
                                    ),
                            )
                            .child(div().w(px(230.0)).child(Input::new(&shell.font_search).small())),
                    )
                    // Base Font Size selector
                    .child(
                        h_flex()
                            .gap(px(6.0))
                            .items_center()
                            .child(div().text_xs().text_color(p.text_secondary).child("Base Size:"))
                            .children([12.5f32, 13.5, 14.0, 15.0, 16.0].into_iter().map(|sz| {
                                filter_chip(
                                    SharedString::from(format!("fsz-{}", (sz * 10.0) as u32)),
                                    format!("{sz:.1}px"),
                                    (cfg.appearance.font_size - sz).abs() < 0.25,
                                    p,
                                )
                                .on_click(cx.listener(move |this, _, window, cx| {
                                    this.set_font_size(sz, window, cx);
                                }))
                            })),
                    )
                    // Live font picker columns (UI Font + Monospace Font)
                    .child(
                        h_flex()
                            .w_full()
                            .gap(px(12.0))
                            .items_start()
                            .child(
                                v_flex()
                                    .flex_1()
                                    .gap(px(6.0))
                                    .child(
                                        div()
                                            .text_xs()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(p.text_muted)
                                            .child("INTERFACE FONT (CLICK TO APPLY LIVE)"),
                                    )
                                    .child({
                                        let mut grid = h_flex().w_full().flex_wrap().gap(px(6.0));
                                        for fam in ui_fonts {
                                            let active = fam.eq_ignore_ascii_case(&shell.resolved_ui_font);
                                            let f_clone = fam.clone();
                                            grid = grid.child(
                                                div()
                                                    .id(SharedString::from(format!("uifont-{fam}")))
                                                    .px(px(10.0))
                                                    .py(px(6.0))
                                                    .rounded(px(6.0))
                                                    .bg(if active {
                                                        p.accent_soft
                                                    } else {
                                                        p.surface_elevated
                                                    })
                                                    .border_1()
                                                    .border_color(if active {
                                                        p.accent
                                                    } else {
                                                        p.border_subtle
                                                    })
                                                    .cursor_pointer()
                                                    .hover(|s| s.bg(p.surface_hover))
                                                    .on_click(cx.listener(move |this, _, window, cx| {
                                                        this.set_ui_font(f_clone.clone(), window, cx);
                                                    }))
                                                    .child(
                                                        div()
                                                            .text_xs()
                                                            .font_family(SharedString::from(fam.clone()))
                                                            .text_color(if active {
                                                                p.accent
                                                            } else {
                                                                p.text_primary
                                                            })
                                                            .child(fam),
                                                    ),
                                            );
                                        }
                                        grid
                                    }),
                            )
                            .child(
                                v_flex()
                                    .w(px(300.0))
                                    .flex_shrink_0()
                                    .gap(px(6.0))
                                    .child(
                                        div()
                                            .text_xs()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(p.text_muted)
                                            .child("MONOSPACE FONT"),
                                    )
                                    .child({
                                        let mut col = v_flex().w_full().gap(px(4.0));
                                        for fam in mono_fonts {
                                            let active = fam.eq_ignore_ascii_case(&shell.resolved_mono_font);
                                            let f_clone = fam.clone();
                                            col = col.child(
                                                div()
                                                    .id(SharedString::from(format!("monofont-{fam}")))
                                                    .px(px(9.0))
                                                    .py(px(5.0))
                                                    .rounded(px(6.0))
                                                    .bg(if active {
                                                        p.accent_soft
                                                    } else {
                                                        p.surface_elevated
                                                    })
                                                    .border_1()
                                                    .border_color(if active {
                                                        p.accent
                                                    } else {
                                                        p.border_subtle
                                                    })
                                                    .cursor_pointer()
                                                    .hover(|s| s.bg(p.surface_hover))
                                                    .on_click(cx.listener(move |this, _, window, cx| {
                                                        this.set_mono_font(f_clone.clone(), window, cx);
                                                    }))
                                                    .child(
                                                        div()
                                                            .text_xs()
                                                            .font_family(SharedString::from(fam.clone()))
                                                            .text_color(if active {
                                                                p.accent
                                                            } else {
                                                                p.text_primary
                                                            })
                                                            .truncate()
                                                            .child(fam),
                                                    ),
                                            );
                                        }
                                        col
                                    }),
                            ),
                    ),
            ),
        )
        // AppImage Hub preferences
        .child(
            card(p, pad).child(
                v_flex()
                    .gap(px(10.0))
                    .child(
                        div()
                            .text_sm()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(p.text_primary)
                            .child("AppImage Hub Preferences"),
                    )
                    .child(
                        h_flex()
                            .justify_between()
                            .items_center()
                            .child(div().text_xs().text_color(p.text_secondary).child("Managed Library Directory"))
                            .child(pill(
                                cfg.appimages.managed_dir.clone(),
                                p.surface_elevated,
                                p.text_primary,
                            )),
                    )
                    .child(
                        h_flex()
                            .justify_between()
                            .items_center()
                            .child(
                                v_flex()
                                    .child(div().text_xs().text_color(p.text_primary).child("Prefer zsync Binary Delta Updates"))
                                    .child(div().text_xs().text_color(p.text_muted).child("Download only changed byte ranges instead of full AppImages")),
                            )
                            .child(
                                Switch::new("set-ai-delta")
                                    .checked(cfg.appimages.prefer_delta_updates)
                                    .on_click(cx.listener(|this, checked, _, cx| {
                                        this.config.appimages.prefer_delta_updates = *checked;
                                        let _ = this.config.save();
                                        cx.notify();
                                    })),
                            ),
                    )
                    .child(
                        h_flex()
                            .justify_between()
                            .items_center()
                            .child(
                                v_flex()
                                    .child(div().text_xs().text_color(p.text_primary).child("Keep Rollback Backup on Update"))
                                    .child(div().text_xs().text_color(p.text_muted).child("Store previous binary so you can revert with one click")),
                            )
                            .child(
                                Switch::new("set-ai-rollback")
                                    .checked(cfg.appimages.keep_rollback_backup)
                                    .on_click(cx.listener(|this, checked, _, cx| {
                                        this.config.appimages.keep_rollback_backup = *checked;
                                        let _ = this.config.save();
                                        cx.notify();
                                    })),
                            ),
                    )
                    .child(
                        div()
                            .text_xs()
                            .font_family(mono)
                            .text_color(p.text_muted)
                            .child(format!(
                                "Scanned folders: {}",
                                cfg.appimages.scan_dirs.join("  ·  ")
                            )),
                    ),
            ),
        )
}
