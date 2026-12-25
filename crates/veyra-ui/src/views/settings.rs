use crate::shell::VeyraShell;
use crate::state::SettingsTab;
use crate::widgets::{
    BtnTone, meta_row, section_heading, segment_item, segmented_track, setting_row, veyra_btn,
    veyra_input, veyra_toggle,
};
use gpui_kit::component::{Icon, IconName, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use veyra_core::{AccentPreset, ThemePreference, UiDensity, VeyraConfig};
use veyra_theme::accent_swatch_color;

/// Iconic 2-column Lycoris Settings workspace:
/// Left secondary navigation rail with subtle accent-wash active pill +
/// Right centered open architectural canvas with hairline-separated setting rows.
pub fn render_settings(
    shell: &VeyraShell,
    window: &Window,
    cx: &mut Context<VeyraShell>,
) -> impl IntoElement {
    let p = &shell.palette;

    let content: AnyElement = match shell.settings_tab {
        SettingsTab::General => render_general_tab(shell, cx).into_any_element(),
        SettingsTab::Appearance => render_appearance_tab(shell, cx).into_any_element(),
        SettingsTab::Typography => render_typography_tab(shell, window, cx).into_any_element(),
        SettingsTab::AppImages => render_appimages_tab(shell, cx).into_any_element(),
        SettingsTab::About => render_about_tab(shell, cx).into_any_element(),
    };

    h_flex()
        .size_full()
        .overflow_hidden()
        // Left secondary sub-navigation column (exact Lycoris proportions)
        .child(
            v_flex()
                .w(px(196.0))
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
                        .h(px(30.0))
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
                        .text_size(px(13.0))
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
                            cx.notify();
                        }))
                        .child(tab.label())
                })),
        )
        // Right airy centered open content canvas
        .child(
            div()
                .id("settings-content-scroll")
                .flex_1()
                .min_w_0()
                .h_full()
                .bg(p.bg_canvas)
                .overflow_y_scroll()
                .px(px(40.0))
                .py(px(32.0))
                .child(
                    div()
                        .w_full()
                        .flex()
                        .justify_center()
                        .child(div().w_full().max_w(px(700.0)).child(content)),
                ),
        )
}

fn page_title(title: &'static str, p: &veyra_theme::VeyraPalette) -> Div {
    div()
        .pb(px(22.0))
        .text_size(px(20.0))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(p.text_primary)
        .child(title)
}

fn render_general_tab(shell: &VeyraShell, cx: &mut Context<VeyraShell>) -> impl IntoElement {
    let p = &shell.palette;
    let cfg = &shell.config;
    let cfg_dir = VeyraConfig::config_path()
        .parent()
        .map(|d| d.to_path_buf());

    v_flex()
        .w_full()
        .gap(px(24.0))
        .child(page_title("General", p))
        .child(
            v_flex()
                .w_full()
                .child(section_heading("Behavior", p))
                .child(setting_row(
                    "Check for updates on launch",
                    "Automatically polls active package sources in the background",
                    veyra_toggle("gen-autochk", cfg.general.auto_check_updates, p).on_click(
                        cx.listener(|this, _, _, cx| {
                            this.config.general.auto_check_updates =
                                !this.config.general.auto_check_updates;
                            let _ = this.config.save();
                            this.status_message = "Changes apply immediately".into();
                            cx.notify();
                        }),
                    ),
                    p,
                ))
                .child(setting_row(
                    "Telemetry refresh rate",
                    "Sampling cadence for live CPU, memory, and network graphs",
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
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.config.general.refresh_interval_ms = ms;
                                    let _ = this.config.save();
                                    this.status_message = "Takes effect on next launch".into();
                                    cx.notify();
                                }))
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

fn render_appearance_tab(shell: &VeyraShell, cx: &mut Context<VeyraShell>) -> impl IntoElement {
    let p = &shell.palette;
    let cfg = &shell.config.appearance;

    v_flex()
        .w_full()
        .gap(px(26.0))
        .child(page_title("Appearance", p))
        .child(
            v_flex()
                .w_full()
                .child(section_heading("Theme", p))
                .child(setting_row(
                    "Color scheme",
                    "Obsidian Dark is crafted for calm contrast; Paper Light adapts cleanly for bright rooms",
                    segmented_track(p).children(ThemePreference::ALL.into_iter().map(|pref| {
                        let lbl = match pref {
                            ThemePreference::Dark => "Dark",
                            ThemePreference::Light => "Light",
                            ThemePreference::System => "System",
                        };
                        segment_item(
                            SharedString::from(format!("thm-{lbl}")),
                            lbl,
                            cfg.theme == pref,
                            p,
                        )
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.set_theme_preference(pref, window, cx);
                        }))
                    })),
                    p,
                ))
                .child(setting_row(
                    "Accent color",
                    "Used subtly for active controls, toggles, and focus highlights",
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
                    "Adjusts row height and breathing room across lists",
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
                    "Translucent obsidian glass",
                    "Allows Wayland / Hyprland blur to shine gently through the canvas",
                    veyra_toggle("app-translucent", cfg.translucent, p).on_click(cx.listener(
                        |this, _, window, cx| {
                            let next = !this.config.appearance.translucent;
                            this.set_translucent(next, window, cx);
                        },
                    )),
                    p,
                ))
                .when(cfg.translucent, |el| {
                    el.child(setting_row(
                        "Surface opacity",
                        "Controls how much ambient background shows through the window",
                        segmented_track(p).children([0.78f32, 0.84, 0.87, 0.93, 1.0].into_iter().map(
                            |op| {
                                let pct = (op * 100.0).round() as u32;
                                segment_item(
                                    SharedString::from(format!("op-{pct}")),
                                    format!("{pct}%"),
                                    (cfg.opacity - op).abs() < 0.025,
                                    p,
                                )
                                .on_click(cx.listener(move |this, _, window, cx| {
                                    this.set_opacity(op, window, cx);
                                }))
                            },
                        )),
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
        .child(page_title("Typography", p))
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
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.set_font_size(sz, window, cx);
                            }))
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
                                                        .font_family(SharedString::from(fam.clone()))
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
                                                        .font_family(SharedString::from(fam.clone()))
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
                    veyra_toggle("ai-pref-delta", cfg.prefer_delta_updates, p).on_click(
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
                    veyra_toggle("ai-pref-bak", cfg.keep_rollback_backup, p).on_click(cx.listener(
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
                    veyra_toggle("ai-pref-icons", cfg.auto_extract_icons, p).on_click(cx.listener(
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

fn render_about_tab(shell: &VeyraShell, _cx: &mut Context<VeyraShell>) -> impl IntoElement {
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
                .child(
                    img(ImageSource::Resource(Resource::Embedded(
                        "icons/veyra-256.png".into(),
                    )))
                    .size(px(64.0))
                    .rounded(px(15.0)),
                )
                .child(
                    v_flex()
                        .gap(px(3.0))
                        .child(
                            div()
                                .text_size(px(20.0))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(p.text_primary)
                                .child("Veyra 0.1.0"),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(p.text_muted)
                                .child("GPU-accelerated Linux Control Center & AppImage Hub · Rust + GPUI"),
                        ),
                ),
        )
        .child(
            v_flex()
                .w_full()
                .child(section_heading("Environment", p))
                .child(meta_row("Distribution", shell.distro.pretty_name.clone(), false, &shell.resolved_mono_font, p))
                .child(meta_row("Kernel", shell.distro.kernel.clone(), true, &shell.resolved_mono_font, p))
                .child(meta_row("Desktop", format!("{} ({})", shell.distro.desktop, shell.distro.session.label()), false, &shell.resolved_mono_font, p))
                .child(meta_row("Backends", shell.capabilities.active_package_backends().join(", "), false, &shell.resolved_mono_font, p))
                .child(meta_row("UI font", shell.resolved_ui_font.clone(), false, &shell.resolved_mono_font, p))
                .child(meta_row("Monospace font", shell.resolved_mono_font.clone(), true, &shell.resolved_mono_font, p)),
        )
}
