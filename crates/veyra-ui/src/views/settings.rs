use crate::shell::VeyraShell;
use crate::state::{ConfirmAction, ConfirmDialog, NavSection, SettingsTab};
use crate::widgets::{
    BtnTone, app_icon_view, meta_row, section_heading, segment_item, segmented_track, setting_row,
    status_dot, tag, veyra_brand_icon, veyra_btn, veyra_btn_sm, veyra_input, veyra_toggle,
};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{Icon, IconName, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use veyra_core::{AccentPreset, ThemePreference, UiDensity, VeyraConfig};
use veyra_packages::{SelfUpdateTarget, VeyraUpdateStatus};
use veyra_theme::accent_swatch_color;

pub fn render_settings(
    shell: &VeyraShell,
    window: &Window,
    cx: &mut Context<VeyraShell>,
) -> impl IntoElement {
    let p = &shell.palette;
    let narrow = window.viewport_size().width < px(1080.);

    let content: AnyElement = match shell.settings_tab {
        SettingsTab::General => render_general_tab(shell, cx).into_any_element(),
        SettingsTab::Appearance => render_appearance_tab(shell, cx).into_any_element(),
        SettingsTab::Typography => render_typography_tab(shell, window, cx).into_any_element(),
        SettingsTab::AppImages => render_appimages_tab(shell, cx).into_any_element(),
        SettingsTab::System => render_system_tab(shell, window, cx).into_any_element(),
        SettingsTab::DefaultApps => render_default_apps_tab(shell, cx).into_any_element(),
        SettingsTab::About => render_about_tab(shell, window, cx).into_any_element(),
    };

    h_flex()
        .size_full()
        .overflow_hidden()
        // Left secondary sub-navigation column (exact Lycoris proportions)
        .child(
            v_flex()
                .w(px(if narrow { 150. } else { 196. }))
                .h_full()
                .flex_shrink_0()
                .bg(p.bg_secondary)
                .border_r_1()
                .border_color(p.hairline)
                .p(px(10.0))
                .gap(px(2.0))
                .children(SettingsTab::ALL.into_iter().map(|tab| {
                    let active = shell.settings_tab == tab;
                    div()
                        .id(SharedString::from(format!("set-tab-{}", tab.label())))
                        .w_full()
                        .h(px(32.0))
                        .px(px(10.0))
                        .rounded(px(6.0))
                        .bg(if active {
                            p.accent_wash
                        } else {
                            hsla(0., 0., 0., 0.)
                        })
                        .hover(|s| {
                            s.bg(if active {
                                p.accent_wash_hover
                            } else {
                                p.bg_hover
                            })
                            .text_color(p.text_primary)
                        })
                        .cursor_pointer()
                        .flex()
                        .items_center()
                        .text_sm()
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
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.settings_tab = tab;
                            if tab == SettingsTab::About
                                && this.veyra_update_status.is_none()
                                && !this.veyra_update_checking
                            {
                                this.check_veyra_self_update(cx);
                            }
                            if tab == SettingsTab::DefaultApps
                                && this.default_apps.slots.is_empty()
                                && !this.default_apps_loading
                            {
                                this.reload_default_apps(cx);
                            }
                            cx.notify();
                        }))
                        .child(tab.label())
                })),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .h_full()
                .bg(p.bg_canvas)
                .px(px(if narrow { 22. } else { 40. }))
                .py(px(28.0))
                .overflow_y_scrollbar()
                .id(shell.settings_tab.label())
                .child(div().w_full().max_w(px(720.0)).child(content)),
        )
}

fn page_title(title: &'static str, p: &veyra_theme::VeyraPalette) -> Div {
    div()
        .text_size(px(23.0))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(p.text_primary)
        .child(title)
}

fn render_general_tab(shell: &VeyraShell, cx: &mut Context<VeyraShell>) -> impl IntoElement {
    let p = &shell.palette;
    let cfg = &shell.config;
    let cfg_dir = VeyraConfig::config_path().parent().map(|d| d.to_path_buf());

    v_flex()
        .w_full()
        .gap(px(24.0))
        .child(page_title("General", p))
        .child(
            v_flex()
                .w_full()
                .child(section_heading("Behavior", p))
                .child(setting_row(
                    "Reduce motion",
                    "Skip page transitions and loading animations.",
                    veyra_toggle("reduce-motion", cfg.general.reduce_motion, p)
                        .aria_label("Reduce motion")
                        .on_click(cx.listener(|s, _, _, cx| {
                            s.config.general.reduce_motion = !s.config.general.reduce_motion;
                            if let Err(e) = s.config.save() {
                                s.status_message = e.to_string();
                            }
                            cx.notify();
                        })), p,
                ))
                .child(setting_row(
                    "Check for updates on launch",
                    "Check enabled package sources in the background.",
                    veyra_toggle("gen-autochk", cfg.general.auto_check_updates, p)
                        .aria_label("Check for updates on launch")
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.config.general.auto_check_updates =
                                !this.config.general.auto_check_updates;
                            let _ = this.config.save();
                            this.status_message = "Changes apply immediately".into();
                            cx.notify();
                        })),
                    p,
                ))
                .child(setting_row(
                    "Telemetry refresh rate",
                    "How often to refresh CPU, memory and network charts.",
                    segmented_track(p).children(
                        [(1000u64, "1s"), (1500, "1.5s"), (3000, "3s")]
                            .into_iter()
                            .map(|(ms, lbl)| {
                                segment_item(
                                    SharedString::from(format!("ref-{ms}")),
                                    lbl,
                                    cfg.general.refresh_interval_ms == ms,
                                    p,
                                )
                                .on_click(cx.listener(
                                    move |this, _, _, cx| {
                                        this.config.general.refresh_interval_ms = ms;
                                        let _ = this.config.save();
                                        this.status_message = "Takes effect on next launch".into();
                                        cx.notify();
                                    },
                                ))
                            }),
                    ),
                    p,
                )),
        )
        .child(
            v_flex()
                .w_full()
                .child(section_heading("Files", p))
                .child(setting_row(
                    "Configuration file",
                    VeyraConfig::config_path().to_string_lossy().to_string(),
                    veyra_btn("gen-open-cfg", "Open folder", None, BtnTone::Subtle, p).on_click(
                        cx.listener(move |this, _, _, cx| {
                            if let Some(dir) = &cfg_dir {
                                this.open_folder(dir, cx);
                            }
                        }),
                    ),
                    p,
                )),
        )
}

fn theme_preview(
    pref: ThemePreference,
    selected: bool,
    p: &veyra_theme::VeyraPalette,
) -> Stateful<Div> {
    let dark = pref != ThemePreference::Light;
    let light = pref != ThemePreference::Dark;
    let rail = if dark { rgb(0x282A2B) } else { rgb(0xE2E5E6) };
    let page = if light { rgb(0xF9FAFA) } else { rgb(0x131516) };
    let ink: Hsla = if light { rgb(0x26282A) } else { rgb(0xF4F5F5) }.into();
    let nav_ink: Hsla = if dark { rgb(0xF4F5F5) } else { rgb(0x26282A) }.into();
    let bar = |width: f32, color| div().w(relative(width)).h(px(4.)).rounded_full().bg(color);

    v_flex()
        .id(pref.label())
        .role(Role::RadioButton)
        .aria_label(pref.label())
        .aria_toggled(if selected {
            Toggled::True
        } else {
            Toggled::False
        })
        .flex_1()
        .min_w_0()
        .gap(px(7.))
        .cursor_pointer()
        .text_color(if selected {
            p.text_primary
        } else {
            p.text_secondary
        })
        .hover(|s| s.text_color(p.text_primary))
        .child(
            div()
                .w_full()
                .p(px(3.))
                .rounded(px(10.))
                .border_2()
                .border_color(if selected { p.accent } else { p.hairline })
                .hover(|s| {
                    s.border_color(if selected {
                        p.accent
                    } else {
                        p.border_control_hover
                    })
                })
                .child(
                    h_flex()
                        .w_full()
                        .h(px(84.))
                        .rounded(px(5.))
                        .overflow_hidden()
                        .child(
                            v_flex()
                                .w(relative(0.32))
                                .h_full()
                                .bg(rail)
                                .p(px(8.))
                                .gap(px(8.))
                                .child(bar(0.55, nav_ink.opacity(0.55)))
                                .child(
                                    div()
                                        .w_full()
                                        .h(px(10.))
                                        .rounded(px(2.))
                                        .bg(p.accent.opacity(0.6)),
                                )
                                .child(bar(0.85, nav_ink.opacity(0.24)))
                                .child(bar(0.65, nav_ink.opacity(0.24))),
                        )
                        .child(
                            v_flex()
                                .flex_1()
                                .h_full()
                                .bg(page)
                                .p(px(12.))
                                .gap(px(8.))
                                .child(bar(0.55, ink.opacity(0.74)))
                                .child(bar(0.95, ink.opacity(0.17)))
                                .child(bar(0.7, ink.opacity(0.17)))
                                .child(
                                    div()
                                        .mt(px(5.))
                                        .w(relative(0.4))
                                        .h(px(10.))
                                        .rounded(px(3.))
                                        .bg(p.accent),
                                ),
                        ),
                ),
        )
        .child(
            h_flex()
                .justify_center()
                .items_center()
                .gap(px(5.))
                .text_size(rems(0.82))
                .when(selected, |row| {
                    row.child(
                        Icon::new(IconName::Check)
                            .size(px(14.))
                            .text_color(p.accent),
                    )
                })
                .child(pref.label()),
        )
}

fn render_appearance_tab(shell: &VeyraShell, cx: &mut Context<VeyraShell>) -> impl IntoElement {
    let p = &shell.palette;
    let cfg = &shell.config.appearance;

    v_flex()
        .w_full()
        .gap(px(26.0))
        .child(page_title("Veyra theme", p))
        .child(setting_row(
            "Looking for your desktop wallpaper?",
            "Change GTK themes, icons and cursors in Appearance.",
            veyra_btn("go-appearance", "Desktop appearance", Some(IconName::Palette), BtnTone::Subtle, p)
                .on_click(cx.listener(|s, _, _, cx| s.navigate(NavSection::Appearance, cx))), p,
        ))
        .child(
            v_flex()
                .w_full()
                .child(section_heading("Color scheme", p))
                .child(
                    h_flex()
                        .w_full()
                        .gap(px(14.))
                        .pt(px(8.))
                        .pb(px(14.))
                        .children(ThemePreference::ALL.into_iter().map(|pref| {
                            theme_preview(pref, cfg.theme == pref, p).on_click(cx.listener(
                                move |this, _, window, cx| {
                                    this.set_theme_preference(pref, window, cx);
                                },
                            ))
                        })),
                )
                .child(setting_row(
                    "Accent color",
                    "Highlights selections and controls.",
                    h_flex()
                        .gap(px(10.0))
                        .items_center()
                        .child(
                            div()
                                .text_xs()
                                .text_color(p.text_muted)
                                .child(cfg.accent.label()),
                        )
                        .child(h_flex().gap(px(6.0)).items_center().children(
                            AccentPreset::ALL.into_iter().map(|acc| {
                                let selected = cfg.accent == acc;
                                let swatch = accent_swatch_color(acc);
                                div()
                                    .id(SharedString::from(format!("acc-{}", acc.label())))
                                    .role(Role::RadioButton)
                                    .aria_label(acc.label())
                                    .aria_toggled(if selected {
                                        Toggled::True
                                    } else {
                                        Toggled::False
                                    })
                                    .tooltip(move |window, cx| {
                                        gpui_kit::component::tooltip::Tooltip::new(acc.label())
                                            .build(window, cx)
                                    })
                                    .size(px(22.0))
                                    .rounded_full()
                                    .border_2()
                                    .border_color(if selected {
                                        p.text_primary
                                    } else {
                                        hsla(0., 0., 0., 0.)
                                    })
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .cursor_pointer()
                                    .hover(|s| s.border_color(p.border_control_hover))
                                    .on_click(cx.listener(move |this, _, window, cx| {
                                        this.set_accent(acc, window, cx);
                                    }))
                                    .child(div().size(px(14.0)).rounded_full().bg(swatch))
                            }),
                        )),
                    p,
                ))
                .child(setting_row(
                    "Density",
                    "Spacing between items in lists.",
                    segmented_track(p).children(UiDensity::ALL.into_iter().map(|dens| {
                        segment_item(
                            SharedString::from(format!("dens-{}", dens.label())),
                            dens.label(),
                            cfg.density == dens,
                            p,
                        )
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.set_density(dens, cx);
                        }))
                    })),
                    p,
                )),
        )
        .child(
            v_flex()
                .w_full()
                .child(section_heading("Window surface", p))
                .child(setting_row(
                    "Translucent background",
                    "Show the desktop through dark surfaces. Blur depends on your compositor.",
                    veyra_toggle("app-translucent", cfg.translucent, p)
                        .aria_label("Translucent background")
                        .on_click(cx.listener(|this, _, window, cx| {
                            let next = !this.config.appearance.translucent;
                            this.set_translucent(next, window, cx);
                        })),
                    p,
                ))
                .when(cfg.translucent, |el| {
                    el.child(setting_row(
                        "Surface opacity",
                        "Higher values hide more of the desktop.",
                        segmented_track(p).children(
                            [0.78f32, 0.84, 0.87, 0.93, 1.0].into_iter().map(|op| {
                                let pct = (op * 100.0).round() as u32;
                                segment_item(
                                    SharedString::from(format!("op-{pct}")),
                                    format!("{pct}%"),
                                    (cfg.opacity - op).abs() < 0.025,
                                    p,
                                )
                                .on_click(cx.listener(
                                    move |this, _, window, cx| {
                                        this.set_opacity(op, window, cx);
                                    },
                                ))
                            }),
                        ),
                        p,
                    ))
                }),
        )
}

fn render_typography_tab(
    shell: &VeyraShell,
    window: &Window,
    cx: &mut Context<VeyraShell>,
) -> impl IntoElement {
    let p = &shell.palette;
    let cfg = &shell.config.appearance;
    let font_query = shell.font_search.read(cx).value().to_lowercase();

    // Pin active + curated fonts first when search is empty so Google Sans & JetBrainsMono shine immediately!
    let mut ui_fonts: Vec<String> = Vec::new();
    if font_query.is_empty() {
        for fav in [
            shell.resolved_ui_font.as_str(),
            "Google Sans",
            "Google Sans Flex",
            "Inter",
            "Adwaita Sans",
            "Noto Sans",
            "Liberation Sans",
        ] {
            if let Some(exact) = shell
                .system_fonts
                .all_families
                .iter()
                .find(|f| f.eq_ignore_ascii_case(fav))
                && !ui_fonts.iter().any(|x| x.eq_ignore_ascii_case(exact))
            {
                ui_fonts.push(exact.clone());
            }
        }
    }
    for fam in &shell.system_fonts.all_families {
        if ui_fonts.len() >= 60 {
            break;
        }
        if (font_query.is_empty() || fam.to_lowercase().contains(&font_query))
            && !ui_fonts.iter().any(|x| x.eq_ignore_ascii_case(fam))
        {
            ui_fonts.push(fam.clone());
        }
    }

    let mut mono_fonts: Vec<String> = Vec::new();
    if font_query.is_empty() {
        for fav in [
            shell.resolved_mono_font.as_str(),
            "JetBrainsMono Nerd Font",
            "JetBrains Mono",
            "CaskaydiaCove Nerd Font",
            "Fira Code",
            "Hack",
            "Adwaita Mono",
        ] {
            if let Some(exact) = shell
                .system_fonts
                .mono_families
                .iter()
                .find(|f| f.eq_ignore_ascii_case(fav))
                && !mono_fonts.iter().any(|x| x.eq_ignore_ascii_case(exact))
            {
                mono_fonts.push(exact.clone());
            }
        }
    }
    for fam in &shell.system_fonts.mono_families {
        if mono_fonts.len() >= 40 {
            break;
        }
        if (font_query.is_empty() || fam.to_lowercase().contains(&font_query))
            && !mono_fonts.iter().any(|x| x.eq_ignore_ascii_case(fam))
        {
            mono_fonts.push(fam.clone());
        }
    }

    v_flex()
        .w_full()
        .gap(px(24.0))
        .child(page_title("Veyra fonts", p))
        .child(
            v_flex()
                .w_full()
                .child(section_heading("Scale & filter", p))
                .child(setting_row(
                    "Interface size",
                    "Base text scale applied across labels, menus, and controls",
                    segmented_track(p).children([12.5f32, 13.5, 14.0, 15.0, 16.0].into_iter().map(
                        |sz| {
                            segment_item(
                                SharedString::from(format!("fsz-{}", (sz * 10.0) as u32)),
                                format!("{sz:.1}"),
                                (cfg.font_size - sz).abs() < 0.25,
                                p,
                            )
                            .on_click(cx.listener(
                                move |this, _, window, cx| {
                                    this.set_font_size(sz, window, cx);
                                },
                            ))
                        },
                    )),
                    p,
                ))
                .child(setting_row(
                    "Search installed fonts",
                    format!(
                        "{} Fontconfig families available · UI: {} · Mono: {}",
                        shell.system_fonts.all_families.len(),
                        shell.resolved_ui_font,
                        shell.resolved_mono_font
                    ),
                    div().w(px(230.0)).child(veyra_input(
                        "font-search-box",
                        &shell.font_search,
                        Some(IconName::Search),
                        window,
                        cx,
                        p,
                    )),
                    p,
                ))
                .child(setting_row(
                    "Fonts library & downloads",
                    "Preview weights live, import local archives, or install from Google Fonts and Nerd Fonts.",
                    veyra_btn(
                        "typo-open-hub",
                        "Open Fonts Hub",
                        Some(IconName::ALargeSmall),
                        BtnTone::Subtle,
                        p,
                    )
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.navigate(NavSection::Fonts, cx);
                    })),
                    p,
                )),
        )
        // Two clean hairline-divided font lists
        .child(
            h_flex()
                .w_full()
                .gap(px(28.0))
                .items_start()
                .child(
                    v_flex()
                        .flex_1()
                        .min_w_0()
                        .child(section_heading("Interface font", p))
                        .child({
                            let mut col = v_flex().w_full();
                            for fam in ui_fonts {
                                let active = fam.eq_ignore_ascii_case(&shell.resolved_ui_font);
                                let f_clone = fam.clone();
                                col = col.child(
                                    div()
                                        .id(SharedString::from(format!("uifont-{fam}")))
                                        .w_full()
                                        .px(px(10.0))
                                        .py(px(7.0))
                                        .rounded(px(6.0))
                                        .bg(if active {
                                            p.accent_wash
                                        } else {
                                            hsla(0., 0., 0., 0.)
                                        })
                                        .hover(|s| {
                                            s.bg(if active {
                                                p.accent_wash_hover
                                            } else {
                                                p.bg_hover
                                            })
                                        })
                                        .cursor_pointer()
                                        .on_click(cx.listener(move |this, _, window, cx| {
                                            this.set_ui_font(f_clone.clone(), window, cx);
                                        }))
                                        .child(
                                            h_flex()
                                                .justify_between()
                                                .items_center()
                                                .child(
                                                    div()
                                                        .text_size(px(13.0))
                                                        .font_family(SharedString::from(
                                                            fam.clone(),
                                                        ))
                                                        .text_color(if active {
                                                            p.text_primary
                                                        } else {
                                                            p.text_secondary
                                                        })
                                                        .truncate()
                                                        .child(fam),
                                                )
                                                .when(active, |el| {
                                                    el.child(
                                                        Icon::new(IconName::Check)
                                                            .size(px(13.0))
                                                            .text_color(p.accent),
                                                    )
                                                }),
                                        ),
                                );
                            }
                            col
                        }),
                )
                .child(
                    v_flex()
                        .flex_1()
                        .min_w_0()
                        .child(section_heading("Monospace font", p))
                        .child({
                            let mut col = v_flex().w_full();
                            for fam in mono_fonts {
                                let active = fam.eq_ignore_ascii_case(&shell.resolved_mono_font);
                                let f_clone = fam.clone();
                                col = col.child(
                                    div()
                                        .id(SharedString::from(format!("monofont-{fam}")))
                                        .w_full()
                                        .px(px(10.0))
                                        .py(px(7.0))
                                        .rounded(px(6.0))
                                        .bg(if active {
                                            p.accent_wash
                                        } else {
                                            hsla(0., 0., 0., 0.)
                                        })
                                        .hover(|s| {
                                            s.bg(if active {
                                                p.accent_wash_hover
                                            } else {
                                                p.bg_hover
                                            })
                                        })
                                        .cursor_pointer()
                                        .on_click(cx.listener(move |this, _, window, cx| {
                                            this.set_mono_font(f_clone.clone(), window, cx);
                                        }))
                                        .child(
                                            h_flex()
                                                .justify_between()
                                                .items_center()
                                                .child(
                                                    div()
                                                        .text_xs()
                                                        .font_family(SharedString::from(
                                                            fam.clone(),
                                                        ))
                                                        .text_color(if active {
                                                            p.text_primary
                                                        } else {
                                                            p.text_secondary
                                                        })
                                                        .truncate()
                                                        .child(fam),
                                                )
                                                .when(active, |el| {
                                                    el.child(
                                                        Icon::new(IconName::Check)
                                                            .size(px(13.0))
                                                            .text_color(p.accent),
                                                    )
                                                }),
                                        ),
                                );
                            }
                            col
                        }),
                ),
        )
}

fn render_appimages_tab(shell: &VeyraShell, cx: &mut Context<VeyraShell>) -> impl IntoElement {
    let p = &shell.palette;
    let cfg = &shell.config.appimages;
    let managed = cfg.managed_dir_path();

    v_flex()
        .w_full()
        .gap(px(24.0))
        .child(page_title("AppImages", p))
        .child(
            v_flex()
                .w_full()
                .child(section_heading("Library & updates", p))
                .child(setting_row(
                    "Managed directory",
                    format!("{} · scanned: {}", cfg.managed_dir, cfg.scan_dirs.join(", ")),
                    veyra_btn("ai-open-dir", "Open folder", None, BtnTone::Subtle, p).on_click(
                        cx.listener(move |this, _, _, cx| {
                            this.open_folder(&managed, cx);
                        }),
                    ),
                    p,
                ))
                .child(setting_row(
                    "Prefer zsync binary delta updates",
                    "Downloads only changed byte blocks via HTTP Range requests instead of full AppImages",
                    veyra_toggle("ai-pref-delta", cfg.prefer_delta_updates, p).aria_label("Prefer delta updates").on_click(
                        cx.listener(|this, _, _, cx| {
                            this.config.appimages.prefer_delta_updates =
                                !this.config.appimages.prefer_delta_updates;
                            let _ = this.config.save();
                            cx.notify();
                        }),
                    ),
                    p,
                ))
                .child(setting_row(
                    "Keep rollback backup",
                    "Retains the previous AppImage binary so you can revert after an update",
                    veyra_toggle("ai-pref-bak", cfg.keep_rollback_backup, p).aria_label("Keep rollback backup").on_click(cx.listener(
                        |this, _, _, cx| {
                            this.config.appimages.keep_rollback_backup =
                                !this.config.appimages.keep_rollback_backup;
                            let _ = this.config.save();
                            cx.notify();
                        },
                    )),
                    p,
                ))
                .child(setting_row(
                    "Auto-extract icons & desktop entries",
                    "Safely reads SquashFS payloads with unsquashfs during integration",
                    veyra_toggle("ai-pref-icons", cfg.auto_extract_icons, p).aria_label("Extract icons and desktop entries").on_click(cx.listener(
                        |this, _, _, cx| {
                            this.config.appimages.auto_extract_icons =
                                !this.config.appimages.auto_extract_icons;
                            let _ = this.config.save();
                            cx.notify();
                        },
                    )),
                    p,
                )),
        )
}

fn render_system_tab(
    shell: &VeyraShell,
    window: &Window,
    cx: &mut Context<VeyraShell>,
) -> impl IntoElement {
    let p = &shell.palette;
    let sc = &shell.sys_control;
    let ntp_active = sc.ntp_active;

    const COMMON_TIMEZONES: &[&str] = &[
        "Asia/Tehran",
        "UTC",
        "Europe/London",
        "Europe/Berlin",
        "America/New_York",
        "Asia/Tokyo",
    ];

    v_flex()
        .w_full()
        .gap(px(26.0))
        .child(page_title("System & Input", p))
        // Date, Time & NTP
        .child(
            v_flex()
                .w_full()
                .child(section_heading("Date & time", p))
                .child(setting_row(
                    "Local clock",
                    if sc.local_time.is_empty() {
                        "Reading timedatectl…"
                    } else {
                        sc.local_time.as_str()
                    },
                    tag(
                        if sc.clock_synced {
                            "Synced"
                        } else {
                            "Unsynced"
                        },
                        if sc.clock_synced {
                            p.success_wash
                        } else {
                            p.warning_wash
                        },
                        if sc.clock_synced {
                            p.success
                        } else {
                            p.warning
                        },
                    ),
                    p,
                ))
                .child(setting_row(
                    "Automatic network time (NTP)",
                    "Keep system clock synchronized automatically using systemd-timesyncd.",
                    veyra_toggle("sys-ntp-sw", ntp_active, p)
                        .aria_label("Automatic network time")
                        .on_click(cx.listener(move |this, _, _, cx| {
                            let next = !ntp_active;
                            this.request_confirm(
                                ConfirmDialog {
                                    title: format!(
                                        "{} automatic network time?",
                                        if next { "Enable" } else { "Disable" }
                                    ),
                                    message: "Updates systemd NTP clock synchronization via timedatectl.".into(),
                                    detail: Some("Requires Polkit authorization".into()),
                                    confirm_label: if next { "Enable NTP".into() } else { "Disable NTP".into() },
                                    action: ConfirmAction::SetNtp(next),
                                },
                                cx,
                            );
                        })),
                    p,
                ))
                .child(setting_row(
                    "Timezone",
                    format!(
                        "Current: {}",
                        if sc.timezone.is_empty() {
                            "Unknown"
                        } else {
                            sc.timezone.as_str()
                        }
                    ),
                    segmented_track(p).children(COMMON_TIMEZONES.iter().map(|&tz| {
                        let active = sc.timezone == tz;
                        let short = tz.rsplit('/').next().unwrap_or(tz).replace('_', " ");
                        segment_item(SharedString::from(format!("tz-{tz}")), short, active, p)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                if !active {
                                    this.request_confirm(
                                        ConfirmDialog {
                                            title: format!("Change timezone to {tz}?"),
                                            message:
                                                "Updates the system timezone via timedatectl."
                                                    .into(),
                                            detail: Some(tz.into()),
                                            confirm_label: "Apply timezone".into(),
                                            action: ConfirmAction::SetTimezone(tz.to_string()),
                                        },
                                        cx,
                                    );
                                }
                            }))
                    })),
                    p,
                )),
        )
        // Keyboard & Language
        .child(
            v_flex()
                .w_full()
                .child(section_heading("Keyboard & language", p))
                .child(setting_row(
                    "Active keyboard layout",
                    format!(
                        "Configured: {}",
                        if sc.keyboard_layouts.is_empty() {
                            "System default"
                        } else {
                            sc.keyboard_layouts.as_str()
                        }
                    ),
                    h_flex()
                        .gap(px(8.0))
                        .items_center()
                        .child(tag(
                            if sc.active_keymap.is_empty() {
                                "Default".to_string()
                            } else {
                                sc.active_keymap.clone()
                            },
                            p.accent_wash,
                            p.accent,
                        ))
                        .when(sc.hyprland_keyboard_control, |el| {
                            el.child(
                                veyra_btn(
                                    "sys-kb-next",
                                    "Next layout",
                                    Some(IconName::Globe),
                                    BtnTone::Subtle,
                                    p,
                                )
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.switch_keyboard_layout(cx);
                                })),
                            )
                        }),
                    p,
                ))
                .when(!sc.system_locale.is_empty(), |el| {
                    el.child(meta_row(
                        "System locale",
                        sc.system_locale.clone(),
                        true,
                        &shell.resolved_mono_font,
                        p,
                    ))
                }),
        )
        // Computer Identity (Hostname)
        .child(
            v_flex()
                .w_full()
                .child(section_heading("Computer identity", p))
                .child(setting_row(
                    "Device hostname",
                    format!("Current network name: {}", sc.hostname),
                    h_flex()
                        .gap(px(6.0))
                        .items_center()
                        .child(div().w(px(180.0)).child(veyra_input(
                            "sys-hostname-input",
                            &shell.hostname_input,
                            None,
                            window,
                            cx,
                            p,
                        )))
                        .child(
                            veyra_btn(
                                "sys-hostname-apply",
                                "Rename",
                                None,
                                BtnTone::Subtle,
                                p,
                            )
                            .on_click(cx.listener(|this, _, _, cx| {
                                let next =
                                    this.hostname_input.read(cx).value().trim().to_string();
                                if next.is_empty() || next == this.sys_control.hostname {
                                    this.status_message =
                                        "Enter a new hostname to rename this device".into();
                                    cx.notify();
                                    return;
                                }
                                this.request_confirm(
                                    ConfirmDialog {
                                        title: format!("Rename device to \"{next}\"?"),
                                        message: "Updates the static system hostname using hostnamectl.".into(),
                                        detail: Some(format!(
                                            "{} → {next}",
                                            this.sys_control.hostname
                                        )),
                                        confirm_label: "Rename".into(),
                                        action: ConfirmAction::SetHostname(next),
                                    },
                                    cx,
                                );
                            })),
                        ),
                    p,
                )),
        )
}

fn render_about_tab(
    shell: &VeyraShell,
    window: &Window,
    cx: &mut Context<VeyraShell>,
) -> impl IntoElement {
    let p = &shell.palette;
    v_flex()
        .w_full()
        .gap(px(24.0))
        .child(
            h_flex()
                .gap(px(16.0))
                .items_center()
                .pb(px(18.0))
                .border_b_1()
                .border_color(p.hairline)
                .child(veyra_brand_icon(64.0, window.scale_factor(), p))
                .child(
                    v_flex()
                        .gap(px(3.0))
                        .child(
                            div()
                                .text_size(px(20.0))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(p.text_primary)
                                .child(concat!("Veyra ", env!("CARGO_PKG_VERSION"))),
                        )
                        .child(div().text_xs().text_color(p.text_muted).child(
                            "GPU-accelerated Linux Control Center & AppImage Hub · Rust + GPUI",
                        )),
                ),
        )
        .child(
            v_flex()
                .w_full()
                .gap(px(10.0))
                .child(section_heading("Software update", p))
                .child({
                    let target_note = match &shell.veyra_update_target {
                        SelfUpdateTarget::UserWritable(path) => {
                            format!("Install path: {}", path.display())
                        }
                        SelfUpdateTarget::SystemManaged(path) => {
                            format!("Managed by system package manager ({})", path.display())
                        }
                    };

                    let (dot_col, headline, subtitle, badge) =
                        if let Some(tag_str) = &shell.veyra_update_installed_tag {
                            (
                                p.success,
                                format!("Updated to Veyra {tag_str}"),
                                "Restart Veyra to launch the new version.".to_string(),
                                Some((format!("{tag_str} ready"), p.success_wash, p.success)),
                            )
                        } else if shell.veyra_update_installing {
                            (
                                p.accent,
                                "Downloading & verifying update…".to_string(),
                                "Checking SHA-256 checksum and replacing binary safely.".to_string(),
                                Some(("Installing".into(), p.accent_wash, p.accent)),
                            )
                        } else if shell.veyra_update_checking {
                            (
                                p.accent,
                                "Checking GitHub Releases…".to_string(),
                                target_note.clone(),
                                None,
                            )
                        } else if let Some(err) = &shell.veyra_update_error {
                            (
                                p.warning,
                                "Could not reach GitHub Releases".to_string(),
                                err.clone(),
                                Some(("Offline".into(), p.warning_wash, p.warning)),
                            )
                        } else if let Some(st) = &shell.veyra_update_status {
                            match st {
                                VeyraUpdateStatus::UpToDate { latest_tag, .. } => (
                                    p.success,
                                    "Veyra is up to date".to_string(),
                                    format!("Latest release: {latest_tag} · {target_note}"),
                                    Some(("Up to date".into(), p.success_wash, p.success)),
                                ),
                                VeyraUpdateStatus::UpdateAvailable { release, .. } => (
                                    p.accent,
                                    format!("Veyra {} is available", release.tag),
                                    if release.published_at.is_empty() {
                                        target_note.clone()
                                    } else {
                                        format!(
                                            "Released {} · SHA-256 verified · {target_note}",
                                            release.published_at
                                        )
                                    },
                                    Some((
                                        format!("{} available", release.tag),
                                        p.accent_wash,
                                        p.accent,
                                    )),
                                ),
                            }
                        } else {
                            (
                                p.text_muted,
                                "Automatic GitHub release check".to_string(),
                                target_note.clone(),
                                None,
                            )
                        };

                    let avail_release = shell.veyra_update_status.as_ref().and_then(|st| match st {
                        VeyraUpdateStatus::UpdateAvailable { release, .. } => Some(release.clone()),
                        _ => None,
                    });
                    let can_self_install = matches!(
                        shell.veyra_update_target,
                        SelfUpdateTarget::UserWritable(_)
                    ) && avail_release
                        .as_ref()
                        .is_some_and(|r| r.archive_url.is_some());

                    h_flex()
                        .w_full()
                        .p(px(14.0))
                        .rounded(px(8.0))
                        .bg(p.bg_secondary)
                        .border_1()
                        .border_color(p.hairline)
                        .justify_between()
                        .items_center()
                        .gap(px(12.0))
                        .child(
                            v_flex()
                                .flex_1()
                                .min_w_0()
                                .gap(px(3.0))
                                .child(
                                    h_flex()
                                        .gap(px(7.0))
                                        .items_center()
                                        .child(status_dot(dot_col))
                                        .child(
                                            div()
                                                .text_sm()
                                                .font_weight(FontWeight::MEDIUM)
                                                .text_color(p.text_primary)
                                                .child(headline),
                                        )
                                        .when_some(badge, |r, (lbl, bg, fg)| {
                                            r.child(tag(lbl, bg, fg))
                                        }),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(p.text_muted)
                                        .truncate()
                                        .child(subtitle),
                                ),
                        )
                        .child(
                            h_flex()
                                .gap(px(6.0))
                                .items_center()
                                .flex_shrink_0()
                                .when(shell.veyra_update_installed_tag.is_some(), |r| {
                                    r.child(
                                        veyra_btn(
                                            "about-restart-veyra",
                                            "Restart Veyra",
                                            Some(IconName::RotateCw),
                                            BtnTone::Accent,
                                            p,
                                        )
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.restart_veyra(cx);
                                        })),
                                    )
                                })
                                .when(shell.veyra_update_installed_tag.is_none(), |r| {
                                    let rel_for_btn = avail_release.clone();
                                    let notes_for_btn =
                                        avail_release.as_ref().map(|x| x.html_url.clone());
                                    r.when_some(notes_for_btn, |el, url| {
                                        el.child(
                                            veyra_btn_sm(
                                                "about-rel-notes",
                                                "Release notes",
                                                None,
                                                BtnTone::Subtle,
                                                p,
                                            )
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.open_external_url(&url, cx);
                                            })),
                                        )
                                    })
                                    .when_some(
                                        rel_for_btn.filter(|_| can_self_install),
                                        |el, rel| {
                                            el.child(
                                                veyra_btn_sm(
                                                    "about-install-upd",
                                                    if shell.veyra_update_installing {
                                                        "Updating…"
                                                    } else {
                                                        "Update now"
                                                    },
                                                    Some(IconName::ArrowDown),
                                                    BtnTone::Accent,
                                                    p,
                                                )
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    if !this.veyra_update_installing {
                                                        this.request_confirm(
                                                            ConfirmDialog {
                                                                title: format!(
                                                                    "Update Veyra to {}?",
                                                                    rel.tag
                                                                ),
                                                                message: "Downloads the official GitHub release, verifies its SHA-256 checksum, and atomically replaces your Veyra binary without changing your settings.".into(),
                                                                detail: rel.archive_name.clone(),
                                                                confirm_label: format!(
                                                                    "Update to {}",
                                                                    rel.tag
                                                                ),
                                                                action: ConfirmAction::InstallVeyraUpdate(Box::new(rel.clone())),
                                                            },
                                                            cx,
                                                        );
                                                    }
                                                })),
                                            )
                                        },
                                    )
                                    .child(
                                        veyra_btn_sm(
                                            "about-check-upd",
                                            if shell.veyra_update_checking {
                                                "Checking…"
                                            } else {
                                                "Check for updates"
                                            },
                                            Some(IconName::RefreshCw),
                                            BtnTone::Subtle,
                                            p,
                                        )
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.check_veyra_self_update(cx);
                                        })),
                                    )
                                }),
                        )
                }),
        )
        .child(
            v_flex()
                .w_full()
                .child(section_heading("Environment", p))
                .child(meta_row(
                    "Distribution",
                    shell.distro.pretty_name.clone(),
                    false,
                    &shell.resolved_mono_font,
                    p,
                ))
                .child(meta_row(
                    "Kernel",
                    shell.distro.kernel.clone(),
                    true,
                    &shell.resolved_mono_font,
                    p,
                ))
                .child(meta_row(
                    "Desktop",
                    format!(
                        "{} ({})",
                        shell.distro.desktop,
                        shell.distro.session.label()
                    ),
                    false,
                    &shell.resolved_mono_font,
                    p,
                ))
                .when_some(shell.distro.desktop_shell.clone(), |el, ds| {
                    el.child(meta_row(
                        "Desktop shell",
                        ds,
                        false,
                        &shell.resolved_mono_font,
                        p,
                    ))
                })
                .child(meta_row(
                    "Backends",
                    shell.capabilities.active_package_backends().join(", "),
                    false,
                    &shell.resolved_mono_font,
                    p,
                ))
                .child(meta_row(
                    "UI font",
                    shell.resolved_ui_font.clone(),
                    false,
                    &shell.resolved_mono_font,
                    p,
                ))
                .child(meta_row(
                    "Monospace font",
                    shell.resolved_mono_font.clone(),
                    true,
                    &shell.resolved_mono_font,
                    p,
                )),
        )
}

fn render_default_apps_tab(shell: &VeyraShell, cx: &mut Context<VeyraShell>) -> impl IntoElement {
    let p = &shell.palette;
    let mono = SharedString::from(shell.resolved_mono_font.clone());
    let snap = &shell.default_apps;

    v_flex()
        .w_full()
        .gap(px(22.0))
        .pb(px(28.0))
        .child(
            h_flex()
                .w_full()
                .justify_between()
                .items_end()
                .gap(px(12.0))
                .child(
                    v_flex()
                        .flex_1()
                        .min_w_0()
                        .gap(px(4.0))
                        .child(page_title("Default Apps", p))
                        .child(
                            div()
                                .text_xs()
                                .text_color(p.text_muted)
                                .child("Choose which application opens links, folders, PDFs, images, media, and code across your desktop."),
                        ),
                )
                .child(
                    veyra_btn_sm(
                        "defapps-refresh",
                        if shell.default_apps_loading {
                            "Scanning…"
                        } else {
                            "Refresh"
                        },
                        Some(IconName::RefreshCw),
                        BtnTone::Subtle,
                        p,
                    )
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.reload_default_apps(cx);
                    })),
                ),
        )
        .child(if shell.default_apps_loading && snap.slots.is_empty() {
            div()
                .w_full()
                .p(px(24.0))
                .rounded(px(8.0))
                .bg(p.bg_secondary)
                .border_1()
                .border_color(p.hairline)
                .text_sm()
                .text_color(p.text_muted)
                .child("Discovering installed desktop applications and XDG MIME defaults…")
                .into_any_element()
        } else {
            let mut card = v_flex()
                .w_full()
                .rounded(px(8.0))
                .bg(p.bg_secondary)
                .border_1()
                .border_color(p.hairline)
                .overflow_hidden();

            let total = snap.slots.len();
            for (idx, slot) in snap.slots.iter().enumerate() {
                let cat = slot.category;
                let expanded = shell.expanded_default_cat == Some(cat);
                let is_last = idx + 1 == total;
                let current_label = slot
                    .current_name
                    .clone()
                    .unwrap_or_else(|| "Not set".to_string());
                let has_current = slot.current_desktop_id.is_some();

                let mut group = v_flex().w_full().when(!is_last, |el| {
                    el.border_b_1().border_color(p.hairline)
                });

                group = group.child(
                    h_flex()
                        .id(SharedString::from(format!("defapp-row-{}", cat.id())))
                        .w_full()
                        .px(px(14.0))
                        .py(px(12.0))
                        .justify_between()
                        .items_center()
                        .gap(px(16.0))
                        .cursor_pointer()
                        .bg(if expanded {
                            p.bg_hover
                        } else {
                            hsla(0., 0., 0., 0.)
                        })
                        .hover(|s| s.bg(p.bg_hover))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.expanded_default_cat = if this.expanded_default_cat == Some(cat) {
                                None
                            } else {
                                Some(cat)
                            };
                            cx.notify();
                        }))
                        .child(
                            v_flex()
                                .flex_1()
                                .min_w_0()
                                .gap(px(2.0))
                                .child(
                                    div()
                                        .text_sm()
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(p.text_primary)
                                        .child(cat.label()),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(p.text_muted)
                                        .child(cat.description()),
                                ),
                        )
                        .child(
                            h_flex()
                                .px(px(10.0))
                                .py(px(6.0))
                                .rounded(px(6.0))
                                .bg(p.bg_control)
                                .border_1()
                                .border_color(if expanded { p.accent } else { p.hairline })
                                .gap(px(8.0))
                                .items_center()
                                .flex_shrink_0()
                                .when(has_current, |el| {
                                    el.child(app_icon_view(
                                        slot.current_icon.as_deref(),
                                        &current_label,
                                        18.0,
                                        p,
                                    ))
                                })
                                .child(
                                    div()
                                        .text_xs()
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(if has_current {
                                            p.text_primary
                                        } else {
                                            p.text_muted
                                        })
                                        .max_w(px(170.0))
                                        .truncate()
                                        .child(current_label),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(p.text_muted)
                                        .child(if expanded { "▴" } else { "▾" }),
                                ),
                        ),
                );

                if expanded {
                    let mut picker = v_flex()
                        .w_full()
                        .bg(p.bg_canvas)
                        .border_t_1()
                        .border_color(p.hairline)
                        .px(px(12.0))
                        .py(px(8.0))
                        .gap(px(3.0));

                    if slot.candidates.is_empty() {
                        picker = picker.child(
                            div()
                                .px(px(8.0))
                                .py(px(8.0))
                                .text_xs()
                                .text_color(p.text_muted)
                                .child("No installed applications advertise support for this file type."),
                        );
                    } else {
                        for cand in &slot.candidates {
                            let is_active =
                                slot.current_desktop_id.as_deref() == Some(cand.desktop_id.as_str());
                            let cid = cand.desktop_id.clone();
                            let cname = cand.name.clone();

                            picker = picker.child(
                                h_flex()
                                    .id(SharedString::from(format!(
                                        "defapp-opt-{}-{}",
                                        cat.id(),
                                        cand.desktop_id
                                    )))
                                    .w_full()
                                    .px(px(10.0))
                                    .py(px(7.0))
                                    .rounded(px(6.0))
                                    .justify_between()
                                    .items_center()
                                    .gap(px(10.0))
                                    .cursor_pointer()
                                    .bg(if is_active {
                                        p.accent_wash
                                    } else {
                                        hsla(0., 0., 0., 0.)
                                    })
                                    .hover(|s| {
                                        s.bg(if is_active {
                                            p.accent_wash_hover
                                        } else {
                                            p.bg_hover
                                        })
                                    })
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        if !is_active {
                                            this.apply_default_app(
                                                cat,
                                                cid.clone(),
                                                cname.clone(),
                                                cx,
                                            );
                                        } else {
                                            this.expanded_default_cat = None;
                                            cx.notify();
                                        }
                                    }))
                                    .child(
                                        h_flex()
                                            .flex_1()
                                            .min_w_0()
                                            .gap(px(10.0))
                                            .items_center()
                                            .child(app_icon_view(
                                                cand.icon_path.as_deref(),
                                                &cand.name,
                                                22.0,
                                                p,
                                            ))
                                            .child(
                                                v_flex()
                                                    .flex_1()
                                                    .min_w_0()
                                                    .gap(px(1.0))
                                                    .child(
                                                        div()
                                                            .text_xs()
                                                            .font_weight(FontWeight::MEDIUM)
                                                            .text_color(p.text_primary)
                                                            .truncate()
                                                            .child(cand.name.clone()),
                                                    )
                                                    .child(
                                                        div()
                                                            .text_size(px(10.5))
                                                            .font_family(mono.clone())
                                                            .text_color(p.text_muted)
                                                            .truncate()
                                                            .child(cand.desktop_id.clone()),
                                                    ),
                                            ),
                                    )
                                    .child(
                                        h_flex()
                                            .gap(px(6.0))
                                            .items_center()
                                            .flex_shrink_0()
                                            .child(tag(
                                                cand.source_label.clone(),
                                                p.bg_control,
                                                p.text_muted,
                                            ))
                                            .when(is_active, |el| {
                                                el.child(
                                                    h_flex()
                                                        .gap(px(4.0))
                                                        .items_center()
                                                        .child(
                                                            Icon::new(IconName::Check)
                                                                .size(px(12.0))
                                                                .text_color(p.accent),
                                                        )
                                                        .child(
                                                            div()
                                                                .text_xs()
                                                                .font_weight(FontWeight::MEDIUM)
                                                                .text_color(p.accent)
                                                                .child("Default"),
                                                        ),
                                                )
                                            }),
                                    ),
                            );
                        }
                    }

                    group = group.child(picker);
                }

                card = card.child(group);
            }

            card.into_any_element()
        })
        .child(
            div()
                .text_xs()
                .text_color(p.text_muted)
                .child(format!(
                    "Saved per user in {} via xdg-mime. Changes apply immediately with no root privileges required.",
                    if snap.mimeapps_path.as_os_str().is_empty() {
                        "~/.config/mimeapps.list".to_string()
                    } else {
                        snap.mimeapps_path.display().to_string()
                    }
                )),
        )
}
