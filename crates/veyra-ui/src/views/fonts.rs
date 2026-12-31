use crate::shell::VeyraShell;
use crate::state::{
    ConfirmAction, ConfirmDialog, FontHubTab, GoogleFontCategory, InstalledFontFilter,
    NerdFontFilter, SpecimenPreset,
};
use crate::widgets::{
    BtnTone, empty_state, meta_row, section_heading, segment_item, segmented_track, status_dot,
    tag, veyra_btn, veyra_icon_btn, veyra_input,
};
use gpui_kit::component::scroll::{ScrollableElement as _, Scrollbar};
use gpui_kit::component::slider::Slider;
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{IconName, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use std::ops::Range;
use veyra_core::format_bytes;
use veyra_system::{
    FontFamilyInfo, FontSource, RemoteFontEntry, RemoteFontProvider, veyra_fonts_dir,
};

pub fn render_fonts(
    shell: &VeyraShell,
    window: &Window,
    cx: &mut Context<VeyraShell>,
) -> impl IntoElement {
    let p = &shell.palette;
    let (list_width, inset) = crate::widgets::split_widths(window);
    let query = shell.font_hub_search.read(cx).value().trim().to_lowercase();

    let (left_filters, left_list, left_footer, right_detail) = match shell.font_hub_tab {
        FontHubTab::Defaults => super::language_fonts::panes(shell, &query, window, cx),
        FontHubTab::Installed => build_installed_panes(shell, &query, list_width, window, cx),
        FontHubTab::Google => build_google_panes(shell, &query, window, cx),
        FontHubTab::NerdFonts => build_nerd_panes(shell, &query, window, cx),
    };

    h_flex()
        .size_full()
        .overflow_hidden()
        // LEFT MASTER RAIL (Lycoris 3-column proportion, GPU-virtualized for 120fps scrolling)
        .child(
            v_flex()
                .w(px(list_width))
                .h_full()
                .flex_shrink_0()
                .overflow_hidden()
                .bg(p.bg_secondary)
                .border_r_1()
                .border_color(p.hairline)
                // Row 1: Search + Import + Refresh, Row 2: segmented switcher
                .child(
                    v_flex()
                        .w_full()
                        .px(px(12.0))
                        .py(px(10.0))
                        .gap(px(8.0))
                        .border_b_1()
                        .border_color(p.hairline)
                        .flex_shrink_0()
                        .child(
                            h_flex()
                                .w_full()
                                .gap(px(4.0))
                                .items_center()
                                .child(div().flex_1().min_w_0().child(veyra_input(
                                    "font-hub-search",
                                    if shell.font_hub_tab == FontHubTab::Defaults {
                                        &shell.language_search
                                    } else {
                                        &shell.font_hub_search
                                    },
                                    Some(IconName::Search),
                                    window,
                                    cx,
                                    p,
                                )))
                                .child(
                                    veyra_icon_btn(
                                        "font-import-btn",
                                        IconName::Plus,
                                        "Import local font files or archives",
                                        false,
                                        p,
                                    )
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.import_local_fonts(cx);
                                    })),
                                )
                                .child(
                                    veyra_icon_btn(
                                        "font-refresh-btn",
                                        IconName::RefreshCw,
                                        "Refresh fonts",
                                        false,
                                        p,
                                    )
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.refresh_fonts_tab(cx);
                                    })),
                                ),
                        )
                        .child(
                            segmented_track(p).w_full().children(FontHubTab::ALL.into_iter().map(
                                |tab| {
                                    segment_item(
                                        SharedString::from(format!("fhub-tab-{}", tab.label())),
                                        tab.label(),
                                        shell.font_hub_tab == tab,
                                        p,
                                    )
                                    .px(px(2.0))
                                    .text_xs()
                                    .flex_1()
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.set_font_hub_tab(tab, cx);
                                    }))
                                },
                            )),
                        ),
                )
                // Quiet contextual filter pill strip
                .child(
                    h_flex()
                        .w_full()
                        .px(px(12.0))
                        .py(px(7.0))
                        .border_b_1()
                        .border_color(p.hairline)
                        .gap(px(4.0))
                        .flex_wrap()
                        .flex_shrink_0()
                        .child(left_filters),
                )
                // Virtualized master list (only ~14 visible rows ever rendered!)
                .child(
                    div()
                        .flex_1()
                        .min_h_0()
                        .w_full()
                        .overflow_hidden()
                        .child(left_list),
                )
                // Quiet summary footer
                .child(
                    h_flex()
                        .w_full()
                        .h(px(28.0))
                        .px(px(12.0))
                        .border_t_1()
                        .border_color(p.hairline)
                        .items_center()
                        .justify_between()
                        .flex_shrink_0()
                        .child(
                            div()
                                .text_xs()
                                .text_color(p.text_muted)
                                .truncate()
                                .child(left_footer),
                        ),
                ),
        )
        // RIGHT TYPOGRAPHY STUDIO CANVAS
        .child(
            div()
                .flex_1()
                .min_w_0()
                .h_full()
                .bg(p.bg_canvas)
                .px(px(inset))
                .py(px(28.0))
                .overflow_y_scrollbar()
                .id("font-studio-scroll")
                .child(div().w_full().max_w(px(740.0)).child(right_detail)),
        )
}

// ---------- Lightweight Row Model for Virtualized uniform_list ----------

struct VirtualFontRow {
    id: String,
    title: String,
    subtitle: String,
    badge: Option<(&'static str, Hsla, Hsla)>,
    tile_family: Option<SharedString>,
    selected: bool,
    dimmed: bool,
}

fn render_virtual_font_list(
    list_id: &'static str,
    rows: Vec<VirtualFontRow>,
    scroll_handle: &UniformListScrollHandle,
    row_pad_y: f32,
    p: veyra_theme::VeyraPalette,
    entity: Entity<VeyraShell>,
    is_remote: bool,
) -> AnyElement {
    let count = rows.len();
    let row_height = (42.0 + row_pad_y * 2.0).round();

    div()
        .relative()
        .size_full()
        .child(
            uniform_list(
                list_id,
                count,
                move |range: Range<usize>, _window: &mut Window, _cx: &mut App| {
                    let mut items = Vec::with_capacity(range.len());
                    for idx in range {
                        let Some(row) = rows.get(idx) else {
                            continue;
                        };
                        let row_id = row.id.clone();
                        let ent = entity.clone();
                        let is_sel = row.selected;
                        let is_dimmed = row.dimmed;
                        let badge = row.badge;

                        items.push(
                            div()
                                .w_full()
                                .h(px(row_height))
                                .px(px(8.0))
                                .py(px(1.5))
                                .child(
                                    div()
                                        .id(SharedString::from(format!("{list_id}-r-{idx}")))
                                        .size_full()
                                        .px(px(10.0))
                                        .rounded(px(6.0))
                                        .bg(if is_sel {
                                            p.accent_wash
                                        } else {
                                            hsla(0., 0., 0., 0.)
                                        })
                                        .hover(move |s| {
                                            s.bg(if is_sel {
                                                p.accent_wash_hover
                                            } else {
                                                p.bg_hover
                                            })
                                        })
                                        .cursor_pointer()
                                        .flex()
                                        .items_center()
                                        .on_click(move |_, _, cx| {
                                            ent.update(cx, |this, cx| {
                                                if is_remote {
                                                    this.select_remote_font(row_id.clone(), cx);
                                                } else {
                                                    this.selected_installed_font =
                                                        Some(row_id.clone());
                                                    cx.notify();
                                                }
                                            });
                                        })
                                        .child(
                                            h_flex()
                                                .w_full()
                                                .gap(px(10.0))
                                                .items_center()
                                                .child(specimen_tile(
                                                    "Aa",
                                                    row.tile_family.as_deref(),
                                                    30.0,
                                                    is_sel,
                                                    is_dimmed,
                                                    &p,
                                                ))
                                                .child(
                                                    v_flex()
                                                        .flex_1()
                                                        .min_w_0()
                                                        .gap(px(2.0))
                                                        .child(
                                                            h_flex()
                                                                .w_full()
                                                                .justify_between()
                                                                .items_center()
                                                                .gap(px(6.0))
                                                                .child(
                                                                    div()
                                                                        .flex_1()
                                                                        .min_w_0()
                                                                        .text_sm()
                                                                        .font_weight(
                                                                            FontWeight::MEDIUM,
                                                                        )
                                                                        .text_color(if is_dimmed {
                                                                            p.text_muted
                                                                        } else {
                                                                            p.text_primary
                                                                        })
                                                                        .truncate()
                                                                        .child(row.title.clone()),
                                                                )
                                                                .when_some(
                                                                    badge,
                                                                    |el, (lbl, bg, fg)| {
                                                                        el.child(tag(lbl, bg, fg))
                                                                    },
                                                                ),
                                                        )
                                                        .child(
                                                            div()
                                                                .text_xs()
                                                                .text_color(p.text_muted)
                                                                .truncate()
                                                                .child(row.subtitle.clone()),
                                                        ),
                                                ),
                                        ),
                                ),
                        );
                    }
                    items
                },
            )
            .size_full()
            .py(px(6.0))
            .track_scroll(scroll_handle),
        )
        .child(Scrollbar::vertical(scroll_handle))
        .into_any_element()
}

// ---------- Installed Fonts Tab ----------

fn build_installed_panes(
    shell: &VeyraShell,
    query: &str,
    list_width: f32,
    window: &Window,
    cx: &mut Context<VeyraShell>,
) -> (AnyElement, AnyElement, String, AnyElement) {
    let p = shell.palette;
    let inv = &shell.font_inventory;

    let filtered: Vec<&FontFamilyInfo> = inv
        .families
        .iter()
        .filter(|fam| {
            let matches_filter = match shell.installed_font_filter {
                InstalledFontFilter::All => fam.source != FontSource::Disabled,
                InstalledFontFilter::User => fam.source == FontSource::User,
                InstalledFontFilter::Mono => {
                    fam.is_monospace && fam.source != FontSource::Disabled
                }
                InstalledFontFilter::Variable => {
                    fam.is_variable && fam.source != FontSource::Disabled
                }
                InstalledFontFilter::Disabled => fam.source == FontSource::Disabled,
            };
            if !matches_filter {
                return false;
            }
            if query.is_empty() {
                return true;
            }
            fam.family.to_lowercase().contains(query)
                || fam.format.to_lowercase().contains(query)
                || fam
                    .primary_dir
                    .to_string_lossy()
                    .to_lowercase()
                    .contains(query)
        })
        .collect();

    let selected = shell
        .selected_installed_font
        .as_ref()
        .and_then(|id| inv.families.iter().find(|f| &f.id == id))
        .or_else(|| filtered.first().copied())
        .cloned();

    let active_total = inv.families.len().saturating_sub(inv.disabled_count);
    let compact_pills = list_width < 340.0;

    let filters = h_flex()
        .w_full()
        .gap(px(4.0))
        .flex_wrap()
        .children(InstalledFontFilter::ALL.into_iter().filter_map(|f| {
            let count = match f {
                InstalledFontFilter::All => active_total,
                InstalledFontFilter::User => inv.user_count,
                InstalledFontFilter::Mono => inv.mono_count,
                InstalledFontFilter::Variable => inv.variable_count,
                InstalledFontFilter::Disabled => inv.disabled_count,
            };
            if f == InstalledFontFilter::Disabled
                && count == 0
                && shell.installed_font_filter != InstalledFontFilter::Disabled
            {
                return None;
            }
            let label = if compact_pills {
                f.label().to_string()
            } else {
                format!("{} ({count})", f.label())
            };
            Some(
                filter_pill(
                    SharedString::from(format!("f-inst-{}", f.label())),
                    label,
                    shell.installed_font_filter == f,
                    &p,
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.installed_font_filter = f;
                    this.installed_fonts_scroll.scroll_to_item(0, ScrollStrategy::Top);
                    cx.notify();
                })),
            )
        }))
        .into_any_element();

    let list_el = if shell.fonts_loading && inv.families.is_empty() {
        empty_state(
            "Scanning installed fonts…",
            "Indexing Fontconfig families and your local ~/.local/share/fonts library.",
            &p,
        )
        .into_any_element()
    } else if filtered.is_empty() {
        empty_state(
            "No fonts match",
            "Try another filter, import local font files, or browse Google & Nerd Fonts.",
            &p,
        )
        .into_any_element()
    } else {
        let mono_ff = SharedString::from(shell.resolved_mono_font.clone());
        let rows: Vec<VirtualFontRow> = filtered
            .iter()
            .map(|fam| {
                let is_sel = selected.as_ref().is_some_and(|s| s.id == fam.id);
                let is_ui = fam.family.eq_ignore_ascii_case(&shell.resolved_ui_font);
                let is_mono = fam.family.eq_ignore_ascii_case(&shell.resolved_mono_font);
                let is_disabled = fam.source == FontSource::Disabled;

                let badge = if is_disabled {
                    Some(("Disabled", p.warning_wash, p.warning))
                } else if is_ui {
                    Some(("UI", p.accent_wash, p.accent))
                } else if is_mono {
                    Some(("Mono", p.info_wash, p.info))
                } else if fam.source == FontSource::User {
                    Some(("User", p.bg_selected, p.text_secondary))
                } else {
                    None
                };

                // Keep scrolling locked at 120fps: never parse cold font files off disk for tiny 30px badges.
                // Use the exact typeface when selected/active/already loaded, and crisp UI/Mono fallback otherwise.
                let tile_family = if is_disabled {
                    None
                } else if is_sel
                    || is_ui
                    || is_mono
                    || shell.loaded_preview_families.contains(&fam.family)
                {
                    Some(SharedString::from(fam.family.clone()))
                } else if fam.is_monospace {
                    Some(mono_ff.clone())
                } else {
                    None
                };

                let subtitle = format!(
                    "{} {} · {} · {}",
                    fam.faces.len(),
                    if fam.faces.len() == 1 { "face" } else { "faces" },
                    if fam.is_variable {
                        "Variable"
                    } else {
                        fam.format.as_str()
                    },
                    format_bytes(fam.total_bytes),
                );

                VirtualFontRow {
                    id: fam.id.clone(),
                    title: fam.family.clone(),
                    subtitle,
                    badge,
                    tile_family,
                    selected: is_sel,
                    dimmed: is_disabled,
                }
            })
            .collect();

        render_virtual_font_list(
            "font-list-installed",
            rows,
            &shell.installed_fonts_scroll,
            shell.config.appearance.density.row_padding_y(),
            p,
            cx.entity(),
            false,
        )
    };

    let footer = if shell.fonts_loading && inv.families.is_empty() {
        "Scanning system & user fonts…".to_string()
    } else {
        format!(
            "{active_total} families · {} user · {}",
            inv.user_count,
            format_bytes(inv.total_bytes),
        )
    };

    let detail = if let Some(fam) = selected {
        render_installed_detail(shell, &fam, window, cx).into_any_element()
    } else {
        empty_state(
            "Select a typeface",
            "Pick an installed font on the left to inspect weights, preview custom text, or apply it.",
            &p,
        )
        .into_any_element()
    };

    (filters, list_el, footer, detail)
}

fn render_installed_detail(
    shell: &VeyraShell,
    fam: &FontFamilyInfo,
    window: &Window,
    cx: &mut Context<VeyraShell>,
) -> impl IntoElement {
    let p = &shell.palette;
    let mono = SharedString::from(shell.resolved_mono_font.clone());
    let is_ui = fam.family.eq_ignore_ascii_case(&shell.resolved_ui_font);
    let is_mono = fam.family.eq_ignore_ascii_case(&shell.resolved_mono_font);
    let is_disabled = fam.source == FontSource::Disabled;
    let is_user_managed = fam.source != FontSource::System;
    let narrow = window.viewport_size().width < px(1080.);
    let ui_is_primary = !fam.is_monospace && !is_ui;
    let mono_is_primary = fam.is_monospace && !is_mono;

    let fam_ui = fam.family.clone();
    let fam_mono = fam.family.clone();
    let fam_gtk = fam.family.clone();
    let fam_gtk_mono = fam.is_monospace;
    let fam_dir = fam.primary_dir.clone();
    let fam_toggle = fam.clone();
    let fam_remove = fam.clone();

    let preview_family = if is_disabled {
        None
    } else {
        Some(fam.family.as_str())
    };
    let sample_text = active_specimen_text(shell, cx);

    v_flex()
        .w_full()
        .gap(px(24.0))
        // Editorial Header + Action Bar
        .child(
            v_flex()
                .w_full()
                .gap(px(14.0))
                .pb(px(18.0))
                .border_b_1()
                .border_color(p.hairline)
                .child(
                    h_flex()
                        .w_full()
                        .gap(px(14.0))
                        .items_center()
                        .child(specimen_tile(
                            "Ag",
                            preview_family,
                            54.0,
                            false,
                            is_disabled,
                            p,
                        ))
                        .child(
                            v_flex()
                                .flex_1()
                                .min_w_0()
                                .gap(px(4.0))
                                .child(
                                    h_flex()
                                        .w_full()
                                        .gap(px(8.0))
                                        .items_center()
                                        .flex_wrap()
                                        .child(
                                            div()
                                                .text_size(px(22.0))
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .text_color(p.text_primary)
                                                .truncate()
                                                .child(fam.family.clone()),
                                        )
                                        .when(is_ui, |el| {
                                            el.child(tag("Active UI", p.accent_wash, p.accent))
                                        })
                                        .when(is_mono, |el| {
                                            el.child(tag("Active Mono", p.info_wash, p.info))
                                        })
                                        .when(fam.is_variable, |el| {
                                            el.child(tag("Variable", p.bg_control, p.text_secondary))
                                        })
                                        .when(is_disabled, |el| {
                                            el.child(tag("Disabled", p.warning_wash, p.warning))
                                        }),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(p.text_muted)
                                        .child(format!(
                                            "{} font · {} {} · {} · {}",
                                            fam.source.label(),
                                            fam.faces.len(),
                                            if fam.faces.len() == 1 { "face" } else { "faces" },
                                            fam.format,
                                            format_bytes(fam.total_bytes),
                                        )),
                                ),
                        ),
                )
                .child(
                    h_flex()
                        .w_full()
                        .gap(px(6.0))
                        .flex_wrap()
                        .when(!is_disabled, |el| {
                            el.child(
                                veyra_btn(
                                    "f-use-ui",
                                    if is_ui { "Active UI font" } else { "Use as UI font" },
                                    Some(if is_ui {
                                        IconName::Check
                                    } else {
                                        IconName::ALargeSmall
                                    }),
                                    if ui_is_primary {
                                        BtnTone::Accent
                                    } else {
                                        BtnTone::Subtle
                                    },
                                    p,
                                )
                                .on_click(cx.listener(move |this, _, window, cx| {
                                    this.set_ui_font(fam_ui.clone(), window, cx);
                                })),
                            )
                            .child(
                                veyra_btn(
                                    "f-use-mono",
                                    if is_mono { "Active Mono" } else { "Use as Mono" },
                                    Some(if is_mono {
                                        IconName::Check
                                    } else {
                                        IconName::SquareTerminal
                                    }),
                                    if mono_is_primary {
                                        BtnTone::Accent
                                    } else {
                                        BtnTone::Subtle
                                    },
                                    p,
                                )
                                .on_click(cx.listener(move |this, _, window, cx| {
                                    this.set_mono_font(fam_mono.clone(), window, cx);
                                })),
                            )
                            .child(
                                veyra_btn(
                                    "f-apply-gtk",
                                    if fam_gtk_mono {
                                        "GTK mono"
                                    } else {
                                        "GTK apps"
                                    },
                                    Some(IconName::Palette),
                                    BtnTone::Subtle,
                                    p,
                                )
                                .tooltip(|window, cx| {
                                    Tooltip::new(
                                        "Set default font for GTK desktop apps (asks before changing; never edits Fontconfig)",
                                    )
                                    .build(window, cx)
                                })
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.request_apply_gtk_font(
                                        fam_gtk.clone(),
                                        fam_gtk_mono,
                                        cx,
                                    );
                                })),
                            )
                        })
                        .when(is_disabled, |el| {
                            let ft = fam_toggle.clone();
                            el.child(
                                veyra_btn(
                                    "f-enable-usr",
                                    "Enable font",
                                    Some(IconName::Check),
                                    BtnTone::Accent,
                                    p,
                                )
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.toggle_user_font_enabled(ft.clone(), true, cx);
                                })),
                            )
                        })
                        .child(
                            veyra_btn(
                                "f-open-dir",
                                "Open folder",
                                Some(IconName::FolderOpen),
                                BtnTone::Subtle,
                                p,
                            )
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.open_folder(&fam_dir, cx);
                            })),
                        )
                        .when(fam.source == FontSource::User, |el| {
                            let ft = fam_toggle.clone();
                            el.child(
                                veyra_btn(
                                    "f-disable-usr",
                                    "Disable",
                                    Some(IconName::EyeOff),
                                    BtnTone::Subtle,
                                    p,
                                )
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.toggle_user_font_enabled(ft.clone(), false, cx);
                                })),
                            )
                        })
                        .when(is_user_managed, |el| {
                            let fr = fam_remove.clone();
                            el.child(
                                veyra_btn(
                                    "f-remove-usr",
                                    "Remove",
                                    None,
                                    BtnTone::Danger,
                                    p,
                                )
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.request_confirm(
                                        ConfirmDialog {
                                            title: format!("Remove {}?", fr.family),
                                            message: "This permanently removes the user-installed font files and rebuilds the Fontconfig cache.".into(),
                                            detail: Some(format!(
                                                "{} ({} files · {})",
                                                fr.primary_dir.display(),
                                                fr.faces.len(),
                                                format_bytes(fr.total_bytes)
                                            )),
                                            confirm_label: "Remove font".into(),
                                            action: ConfirmAction::RemoveUserFont(Box::new(
                                                fr.clone(),
                                            )),
                                        },
                                        cx,
                                    );
                                })),
                            )
                        }),
                ),
        )
        // Interactive Live Specimen Stage
        .child(render_specimen_stage(
            shell,
            preview_family,
            if is_disabled {
                SpecimenBadge::Muted("Disabled · enable to render")
            } else {
                SpecimenBadge::Live("Live typeface")
            },
            &sample_text,
            window,
            cx,
        ))
        // Weight & Style Waterfall
        .child(
            v_flex()
                .w_full()
                .gap(px(4.0))
                .child(
                    h_flex()
                        .w_full()
                        .justify_between()
                        .items_center()
                        .child(section_heading("Weights & styles", p))
                        .child(tag(
                            format!(
                                "{} {}",
                                fam.faces.len(),
                                if fam.faces.len() == 1 { "face" } else { "faces" }
                            ),
                            p.bg_control,
                            p.text_muted,
                        )),
                )
                .child({
                    let mut wf = v_flex().w_full();
                    let shown = fam.faces.len().min(16);
                    for face in fam.faces.iter().take(shown) {
                        let mut sample_el = div()
                            .flex_1()
                            .min_w_0()
                            .text_size(px(16.0))
                            .font_weight(FontWeight(face.weight as f32))
                            .text_color(if is_disabled {
                                p.text_muted
                            } else {
                                p.text_primary
                            })
                            .truncate()
                            .child(sample_text.clone());
                        if let Some(f) = preview_family {
                            sample_el = sample_el.font_family(SharedString::from(f.to_string()));
                        }
                        if face.italic {
                            sample_el = sample_el.italic();
                        }

                        wf = wf.child(
                            h_flex()
                                .w_full()
                                .py(px(9.0))
                                .gap(px(14.0))
                                .items_center()
                                .border_b_1()
                                .border_color(p.hairline)
                                .child(
                                    v_flex()
                                        .w(px(if narrow { 92.0 } else { 126.0 }))
                                        .flex_shrink_0()
                                        .gap(px(1.0))
                                        .child(
                                            div()
                                                .text_xs()
                                                .font_weight(FontWeight::MEDIUM)
                                                .text_color(p.text_secondary)
                                                .truncate()
                                                .child(face.style.clone()),
                                        )
                                        .child(
                                            div()
                                                .text_size(px(11.0))
                                                .font_family(mono.clone())
                                                .text_color(p.text_muted)
                                                .child(format!(
                                                    "{}{}",
                                                    face.weight,
                                                    if face.italic { " · italic" } else { "" }
                                                )),
                                        ),
                                )
                                .child(sample_el)
                                .child(
                                    div()
                                        .flex_shrink_0()
                                        .text_xs()
                                        .font_family(mono.clone())
                                        .text_color(p.text_muted)
                                        .child(format_bytes(face.size_bytes)),
                                ),
                        );
                    }
                    if fam.faces.len() > shown {
                        wf = wf.child(
                            div()
                                .pt(px(8.0))
                                .text_xs()
                                .text_color(p.text_muted)
                                .child(format!(
                                    "+ {} more font faces in folder",
                                    fam.faces.len() - shown
                                )),
                        );
                    }
                    wf
                }),
        )
        // Metadata Details
        .child(
            v_flex()
                .w_full()
                .child(section_heading("Details", p))
                .child(meta_row(
                    "Source",
                    match fam.source {
                        FontSource::User => "User library (~/.local/share/fonts)",
                        FontSource::System => "System package (/usr/share/fonts)",
                        FontSource::Disabled => "Disabled in Veyra vault",
                    },
                    false,
                    &shell.resolved_mono_font,
                    p,
                ))
                .child(meta_row(
                    "Format",
                    if fam.is_variable {
                        format!("{} · Variable", fam.format)
                    } else {
                        fam.format.clone()
                    },
                    false,
                    &shell.resolved_mono_font,
                    p,
                ))
                .child(meta_row(
                    "Classification",
                    if fam.is_monospace {
                        "Monospace (fixed-width)"
                    } else {
                        "Proportional"
                    },
                    false,
                    &shell.resolved_mono_font,
                    p,
                ))
                .child(meta_row(
                    "Disk usage",
                    format_bytes(fam.total_bytes),
                    true,
                    &shell.resolved_mono_font,
                    p,
                ))
                .child(meta_row(
                    "Location",
                    fam.primary_dir.to_string_lossy().to_string(),
                    true,
                    &shell.resolved_mono_font,
                    p,
                )),
        )
}

// ---------- Google Fonts Catalog Tab ----------

fn build_google_panes(
    shell: &VeyraShell,
    query: &str,
    window: &Window,
    cx: &mut Context<VeyraShell>,
) -> (AnyElement, AnyElement, String, AnyElement) {
    let p = shell.palette;

    let filtered: Vec<&RemoteFontEntry> = shell
        .google_fonts
        .iter()
        .filter(|entry| {
            let cat_ok = match shell.google_font_category {
                GoogleFontCategory::Popular => true,
                GoogleFontCategory::Sans => entry.category.eq_ignore_ascii_case("Sans Serif"),
                GoogleFontCategory::Serif => entry.category.eq_ignore_ascii_case("Serif"),
                GoogleFontCategory::Mono => entry.category.eq_ignore_ascii_case("Monospace"),
                GoogleFontCategory::Display => {
                    entry.category.eq_ignore_ascii_case("Display")
                        || entry.category.eq_ignore_ascii_case("Handwriting")
                }
                GoogleFontCategory::PersianArabic => entry.supports_persian_arabic(),
            };
            if !cat_ok {
                return false;
            }
            if query.is_empty() {
                return true;
            }
            entry.family.to_lowercase().contains(query)
                || entry.designer.to_lowercase().contains(query)
                || entry.category.to_lowercase().contains(query)
        })
        .collect();

    let selected = shell
        .selected_remote_font
        .as_ref()
        .and_then(|id| shell.google_fonts.iter().find(|e| &e.id == id))
        .or_else(|| filtered.first().copied())
        .cloned();

    let filters = h_flex()
        .w_full()
        .gap(px(4.0))
        .flex_wrap()
        .children(GoogleFontCategory::ALL.into_iter().map(|cat| {
            filter_pill(
                SharedString::from(format!("f-gcat-{}", cat.label())),
                cat.label().to_string(),
                shell.google_font_category == cat,
                &p,
            )
            .on_click(cx.listener(move |this, _, _, cx| {
                this.set_google_font_category(cat, cx);
            }))
        }))
        .into_any_element();

    let list_el = if shell.google_fonts_loading && shell.google_fonts.is_empty() {
        empty_state(
            "Loading Google Fonts…",
            "Fetching the live catalog from fonts.google.com (cached locally for 24h).",
            &p,
        )
        .into_any_element()
    } else if let Some(err) = &shell.google_fonts_error {
        v_flex()
            .w_full()
            .items_center()
            .gap(px(12.0))
            .child(empty_state("Could not load catalog", err.clone(), &p).py(px(32.0)))
            .child(
                veyra_btn(
                    "gfonts-retry",
                    "Retry",
                    Some(IconName::RefreshCw),
                    BtnTone::Subtle,
                    &p,
                )
                .on_click(cx.listener(|this, _, _, cx| {
                    this.load_google_catalog(true, cx);
                })),
            )
            .into_any_element()
    } else if filtered.is_empty() {
        empty_state(
            "No Google Fonts match",
            "Try clearing your search or choosing another category above.",
            &p,
        )
        .into_any_element()
    } else {
        let rows = build_remote_rows(shell, &filtered, selected.as_ref().map(|s| s.id.as_str()));
        render_virtual_font_list(
            "font-list-google",
            rows,
            &shell.google_fonts_scroll,
            shell.config.appearance.density.row_padding_y(),
            p,
            cx.entity(),
            true,
        )
    };

    let footer = if shell.google_fonts_loading {
        "Syncing Google Fonts catalog…".to_string()
    } else if shell.google_fonts.is_empty() {
        "Google Fonts catalog offline".to_string()
    } else {
        format!(
            "{} shown · {} families on Google Fonts",
            filtered.len(),
            shell.google_fonts.len(),
        )
    };

    let detail = if let Some(entry) = selected {
        render_remote_detail(shell, &entry, window, cx).into_any_element()
    } else {
        empty_state(
            "Browse Google Fonts",
            "Select any family to load a live pre-install preview and install all weights in one click.",
            &p,
        )
        .into_any_element()
    };

    (filters, list_el, footer, detail)
}

// ---------- Nerd Fonts Catalog Tab ----------

fn build_nerd_panes(
    shell: &VeyraShell,
    query: &str,
    window: &Window,
    cx: &mut Context<VeyraShell>,
) -> (AnyElement, AnyElement, String, AnyElement) {
    let p = shell.palette;
    let total_nerd = shell.nerd_fonts.len();
    let installed_nerd = shell
        .nerd_fonts
        .iter()
        .filter(|e| e.is_installed_in(&shell.font_inventory))
        .count();

    let filtered: Vec<&RemoteFontEntry> = shell
        .nerd_fonts
        .iter()
        .filter(|entry| {
            let installed = entry.is_installed_in(&shell.font_inventory);
            let f_ok = match shell.nerd_font_filter {
                NerdFontFilter::All => true,
                NerdFontFilter::Installed => installed,
                NerdFontFilter::Available => !installed,
            };
            if !f_ok {
                return false;
            }
            if query.is_empty() {
                return true;
            }
            entry.family.to_lowercase().contains(query)
                || entry.designer.to_lowercase().contains(query)
                || entry.description.to_lowercase().contains(query)
        })
        .collect();

    let selected = shell
        .selected_remote_font
        .as_ref()
        .and_then(|id| shell.nerd_fonts.iter().find(|e| &e.id == id))
        .or_else(|| filtered.first().copied())
        .cloned();

    let filters = h_flex()
        .w_full()
        .gap(px(4.0))
        .flex_wrap()
        .children(NerdFontFilter::ALL.into_iter().map(|f| {
            let cnt = match f {
                NerdFontFilter::All => total_nerd,
                NerdFontFilter::Installed => installed_nerd,
                NerdFontFilter::Available => total_nerd.saturating_sub(installed_nerd),
            };
            filter_pill(
                SharedString::from(format!("f-nerd-{}", f.label())),
                format!("{} ({cnt})", f.label()),
                shell.nerd_font_filter == f,
                &p,
            )
            .on_click(cx.listener(move |this, _, _, cx| {
                this.nerd_font_filter = f;
                this.nerd_fonts_scroll.scroll_to_item(0, ScrollStrategy::Top);
                cx.notify();
            }))
        }))
        .into_any_element();

    let list_el = if filtered.is_empty() {
        empty_state(
            "No Nerd Fonts match",
            "Try switching back to All or clearing the search field.",
            &p,
        )
        .into_any_element()
    } else {
        let rows = build_remote_rows(shell, &filtered, selected.as_ref().map(|s| s.id.as_str()));
        render_virtual_font_list(
            "font-list-nerd",
            rows,
            &shell.nerd_fonts_scroll,
            shell.config.appearance.density.row_padding_y(),
            p,
            cx.entity(),
            true,
        )
    };

    let footer = format!(
        "{total_nerd} curated Nerd Fonts · {installed_nerd} installed · GitHub Releases",
    );

    let detail = if let Some(entry) = selected {
        render_remote_detail(shell, &entry, window, cx).into_any_element()
    } else {
        empty_state(
            "Developer Nerd Fonts",
            "Patched with 10,000+ terminal, Git, Devicon, and Powerline glyphs straight from ryanoasis/nerd-fonts.",
            &p,
        )
        .into_any_element()
    };

    (filters, list_el, footer, detail)
}

// ---------- Shared Remote Row Builder & Studio Detail ----------

fn build_remote_rows(
    shell: &VeyraShell,
    entries: &[&RemoteFontEntry],
    selected_id: Option<&str>,
) -> Vec<VirtualFontRow> {
    let p = shell.palette;
    let mono_ff = SharedString::from(shell.resolved_mono_font.clone());

    entries
        .iter()
        .map(|entry| {
            let is_sel = selected_id.is_some_and(|s| s == entry.id);
            let installed = entry.is_installed_in(&shell.font_inventory);
            let preview_hot = shell.loaded_preview_families.contains(&entry.family)
                || (installed && is_sel);

            let badge = if installed {
                Some(("Installed", p.success_wash, p.success))
            } else if entry.supports_persian_arabic()
                && entry.provider == RemoteFontProvider::GoogleFonts
            {
                Some(("Persian", p.accent_wash, p.accent))
            } else if entry.is_variable {
                Some(("Var", p.bg_control, p.text_muted))
            } else {
                None
            };

            let tile_family = if preview_hot {
                Some(SharedString::from(entry.family.clone()))
            } else if entry.category.eq_ignore_ascii_case("Monospace") {
                Some(mono_ff.clone())
            } else {
                None
            };

            let subtitle = match entry.provider {
                RemoteFontProvider::GoogleFonts => format!(
                    "{} · {} {} · {}",
                    entry.category,
                    entry.weights.len(),
                    if entry.weights.len() == 1 {
                        "weight"
                    } else {
                        "weights"
                    },
                    entry.designer,
                ),
                RemoteFontProvider::NerdFonts => {
                    format!("{} · {}", entry.designer, entry.description)
                }
            };

            VirtualFontRow {
                id: entry.id.clone(),
                title: entry.family.clone(),
                subtitle,
                badge,
                tile_family,
                selected: is_sel,
                dimmed: false,
            }
        })
        .collect()
}

fn render_remote_detail(
    shell: &VeyraShell,
    entry: &RemoteFontEntry,
    window: &Window,
    cx: &mut Context<VeyraShell>,
) -> impl IntoElement {
    let p = &shell.palette;
    let installed = entry.is_installed_in(&shell.font_inventory);
    let preview_loaded = installed || shell.loaded_preview_families.contains(&entry.family);
    let preview_loading = shell
        .loading_preview_family
        .as_deref()
        .is_some_and(|f| f == entry.family);
    let installing_this = shell
        .installing_font_id
        .as_deref()
        .is_some_and(|id| id == entry.id);

    let is_ui = entry.family.eq_ignore_ascii_case(&shell.resolved_ui_font);
    let is_mono = entry.family.eq_ignore_ascii_case(&shell.resolved_mono_font);
    let prefers_mono = entry.category.eq_ignore_ascii_case("Monospace");
    let ui_is_primary = !prefers_mono && !is_ui;
    let mono_is_primary = prefers_mono && !is_mono;

    let specimen_family = if preview_loaded {
        Some(entry.family.as_str())
    } else if entry.category.eq_ignore_ascii_case("Monospace") {
        Some(shell.resolved_mono_font.as_str())
    } else {
        None
    };

    let specimen_badge = if installed {
        SpecimenBadge::Live("Installed · live typeface")
    } else if preview_loaded {
        SpecimenBadge::Live("Live web preview")
    } else if preview_loading {
        SpecimenBadge::Loading("Loading live preview…")
    } else if entry.provider == RemoteFontProvider::NerdFonts {
        SpecimenBadge::Muted("Install to render Nerd glyphs")
    } else {
        SpecimenBadge::Muted("Fallback preview")
    };

    let sample_text = active_specimen_text(shell, cx);
    let entry_install = entry.clone();
    let entry_preview = entry.clone();
    let fam_ui = entry.family.clone();
    let fam_mono = entry.family.clone();
    let web_url = match entry.provider {
        RemoteFontProvider::GoogleFonts => format!(
            "https://fonts.google.com/specimen/{}",
            entry.family.replace(' ', "+")
        ),
        RemoteFontProvider::NerdFonts => "https://www.nerdfonts.com/font-downloads".to_string(),
    };
    let install_dest = match entry.provider {
        RemoteFontProvider::GoogleFonts => veyra_fonts_dir()
            .join("GoogleFonts")
            .join(entry.id.trim_start_matches("google:")),
        RemoteFontProvider::NerdFonts => veyra_fonts_dir()
            .join("NerdFonts")
            .join(entry.archive_name.as_deref().unwrap_or("NerdFont")),
    };

    v_flex()
        .w_full()
        .gap(px(24.0))
        // Header + Primary CTA
        .child(
            v_flex()
                .w_full()
                .gap(px(14.0))
                .pb(px(18.0))
                .border_b_1()
                .border_color(p.hairline)
                .child(
                    h_flex()
                        .w_full()
                        .gap(px(14.0))
                        .items_center()
                        .child(specimen_tile("Ag", specimen_family, 54.0, false, false, p))
                        .child(
                            v_flex()
                                .flex_1()
                                .min_w_0()
                                .gap(px(4.0))
                                .child(
                                    h_flex()
                                        .w_full()
                                        .gap(px(8.0))
                                        .items_center()
                                        .flex_wrap()
                                        .child(
                                            div()
                                                .text_size(px(22.0))
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .text_color(p.text_primary)
                                                .truncate()
                                                .child(entry.family.clone()),
                                        )
                                        .when(installed, |el| {
                                            el.child(tag("Installed", p.success_wash, p.success))
                                        })
                                        .when(entry.is_variable, |el| {
                                            el.child(tag("Variable", p.bg_control, p.text_secondary))
                                        })
                                        .when(entry.supports_persian_arabic(), |el| {
                                            el.child(tag("Persian / Arabic", p.accent_wash, p.accent))
                                        }),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(p.text_muted)
                                        .child(format!(
                                            "{} · Designed by {} · {}",
                                            entry.provider.label(),
                                            entry.designer,
                                            entry.description,
                                        )),
                                ),
                        ),
                )
                .child(
                    h_flex()
                        .w_full()
                        .gap(px(6.0))
                        .flex_wrap()
                        .when(!installed, |el| {
                            let ei = entry_install.clone();
                            el.child(
                                veyra_btn(
                                    "rem-install-btn",
                                    if installing_this {
                                        "Installing…"
                                    } else {
                                        "Install family"
                                    },
                                    Some(IconName::ArrowDown),
                                    BtnTone::Accent,
                                    p,
                                )
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.install_remote_font(ei.clone(), cx);
                                })),
                            )
                        })
                        .when(installed, |el| {
                            let ei = entry_install.clone();
                            el.child(
                                veyra_btn(
                                    "rem-use-ui",
                                    if is_ui { "Active UI font" } else { "Use as UI font" },
                                    Some(if is_ui {
                                        IconName::Check
                                    } else {
                                        IconName::ALargeSmall
                                    }),
                                    if ui_is_primary {
                                        BtnTone::Accent
                                    } else {
                                        BtnTone::Subtle
                                    },
                                    p,
                                )
                                .on_click(cx.listener(move |this, _, window, cx| {
                                    this.set_ui_font(fam_ui.clone(), window, cx);
                                })),
                            )
                            .child(
                                veyra_btn(
                                    "rem-use-mono",
                                    if is_mono { "Active Mono" } else { "Use as Mono" },
                                    Some(if is_mono {
                                        IconName::Check
                                    } else {
                                        IconName::SquareTerminal
                                    }),
                                    if mono_is_primary {
                                        BtnTone::Accent
                                    } else {
                                        BtnTone::Subtle
                                    },
                                    p,
                                )
                                .on_click(cx.listener(move |this, _, window, cx| {
                                    this.set_mono_font(fam_mono.clone(), window, cx);
                                })),
                            )
                            .child(
                                veyra_btn(
                                    "rem-reinstall",
                                    if installing_this {
                                        "Installing…"
                                    } else {
                                        "Reinstall"
                                    },
                                    Some(IconName::ArrowDown),
                                    BtnTone::Subtle,
                                    p,
                                )
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.install_remote_font(ei.clone(), cx);
                                })),
                            )
                        })
                        .when(
                            entry.provider == RemoteFontProvider::GoogleFonts
                                && !preview_loaded
                                && !preview_loading,
                            |el| {
                                el.child(
                                    veyra_btn(
                                        "rem-load-prev",
                                        "Load preview",
                                        Some(IconName::Eye),
                                        BtnTone::Subtle,
                                        p,
                                    )
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.load_google_preview_for(entry_preview.clone(), cx);
                                    })),
                                )
                            },
                        )
                        .child(
                            veyra_btn(
                                "rem-open-web",
                                "Open on Web",
                                Some(IconName::ExternalLink),
                                BtnTone::Subtle,
                                p,
                            )
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.open_external_url(&web_url, cx);
                            })),
                        ),
                ),
        )
        // Interactive Live Specimen Stage
        .child(render_specimen_stage(
            shell,
            specimen_family,
            specimen_badge,
            &sample_text,
            window,
            cx,
        ))
        // Weights & Scripts overview
        .child(
            v_flex()
                .w_full()
                .gap(px(12.0))
                .pb(px(18.0))
                .border_b_1()
                .border_color(p.hairline)
                .child(section_heading("Available weights & scripts", p))
                .child(
                    h_flex()
                        .w_full()
                        .gap(px(6.0))
                        .flex_wrap()
                        .children(entry.weights.iter().map(|&w| {
                            tag(
                                format!("{} {w}", weight_label(w)),
                                p.bg_control,
                                p.text_primary,
                            )
                        }))
                        .when(entry.has_italic, |el| {
                            el.child(tag("Italic", p.accent_wash, p.accent))
                        })
                        .when(entry.is_variable, |el| {
                            el.child(tag("Variable axes", p.info_wash, p.info))
                        }),
                )
                .when(!entry.subsets.is_empty(), |el| {
                    el.child(
                        v_flex()
                            .w_full()
                            .gap(px(6.0))
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(p.text_muted)
                                    .child("Supported scripts"),
                            )
                            .child(
                                h_flex()
                                    .w_full()
                                    .gap(px(5.0))
                                    .flex_wrap()
                                    .children(entry.subsets.iter().take(12).map(|sub| {
                                        let is_fa = sub.eq_ignore_ascii_case("arabic")
                                            || sub.eq_ignore_ascii_case("persian");
                                        tag(
                                            format_subset_label(sub),
                                            if is_fa {
                                                p.accent_wash
                                            } else {
                                                p.bg_control
                                            },
                                            if is_fa { p.accent } else { p.text_secondary },
                                        )
                                    })),
                            ),
                    )
                }),
        )
        // Metadata Details
        .child(
            v_flex()
                .w_full()
                .child(section_heading("Details", p))
                .child(meta_row(
                    "Provider",
                    match entry.provider {
                        RemoteFontProvider::GoogleFonts => "Google Fonts (official CDN)",
                        RemoteFontProvider::NerdFonts => "Nerd Fonts (GitHub Releases)",
                    },
                    false,
                    &shell.resolved_mono_font,
                    p,
                ))
                .child(meta_row(
                    "Category",
                    entry.category.clone(),
                    false,
                    &shell.resolved_mono_font,
                    p,
                ))
                .child(meta_row(
                    "Designer",
                    entry.designer.clone(),
                    false,
                    &shell.resolved_mono_font,
                    p,
                ))
                .child(meta_row(
                    "Rank",
                    match entry.provider {
                        RemoteFontProvider::GoogleFonts => {
                            format!("#{} on Google Fonts", entry.popularity)
                        }
                        RemoteFontProvider::NerdFonts => format!("Curated #{}", entry.popularity),
                    },
                    true,
                    &shell.resolved_mono_font,
                    p,
                ))
                .child(meta_row(
                    "Install directory",
                    install_dest.to_string_lossy().to_string(),
                    true,
                    &shell.resolved_mono_font,
                    p,
                )),
        )
}

// ---------- Shared Typographic Specimen Stage ----------

enum SpecimenBadge {
    Live(&'static str),
    Loading(&'static str),
    Muted(&'static str),
}

fn render_specimen_stage(
    shell: &VeyraShell,
    specimen_family: Option<&str>,
    badge: SpecimenBadge,
    sample_text: &str,
    window: &Window,
    cx: &mut Context<VeyraShell>,
) -> impl IntoElement {
    let p = &shell.palette;
    let mono = SharedString::from(shell.resolved_mono_font.clone());
    let (dot_color, badge_label) = match badge {
        SpecimenBadge::Live(s) => (p.accent, s),
        SpecimenBadge::Loading(s) => (p.warning, s),
        SpecimenBadge::Muted(s) => (p.text_muted, s),
    };

    let mut hero_text = div()
        .w_full()
        .text_size(px(shell.font_preview_size))
        .line_height(relative(1.38))
        .text_color(p.text_primary)
        .child(sample_text.to_string());
    let mut alpha_line = div()
        .w_full()
        .text_size(px(14.0))
        .text_color(p.text_secondary)
        .child("ABCDEFGHIJKLMNOPQRSTUVWXYZ  abcdefghijklmnopqrstuvwxyz");
    let mut num_line = div()
        .w_full()
        .text_size(px(13.0))
        .text_color(p.text_muted)
        .child("0123456789  !@#$%&*  () [] {}  != === => -> :: /* */");

    if let Some(fam) = specimen_family {
        let ff = SharedString::from(fam.to_string());
        hero_text = hero_text.font_family(ff.clone());
        alpha_line = alpha_line.font_family(ff.clone());
        num_line = num_line.font_family(ff);
    }

    v_flex()
        .w_full()
        .gap(px(10.0))
        .child(
            h_flex()
                .w_full()
                .justify_between()
                .items_center()
                .gap(px(8.0))
                .child(section_heading("Live specimen", p))
                .child(
                    h_flex()
                        .gap(px(6.0))
                        .items_center()
                        .child(status_dot(dot_color))
                        .child(div().text_xs().text_color(p.text_muted).child(badge_label)),
                ),
        )
        .child(
            v_flex()
                .w_full()
                .rounded(px(10.0))
                .bg(p.bg_secondary)
                .border_1()
                .border_color(p.hairline)
                .overflow_hidden()
                // Top control bar: Presets + Size slider
                .child(
                    h_flex()
                        .w_full()
                        .px(px(14.0))
                        .py(px(9.0))
                        .border_b_1()
                        .border_color(p.hairline)
                        .justify_between()
                        .items_center()
                        .gap(px(12.0))
                        .flex_wrap()
                        .child(segmented_track(p).children(SpecimenPreset::ALL.into_iter().map(
                            |preset| {
                                let custom_empty = shell
                                    .font_preview_input
                                    .read(cx)
                                    .value()
                                    .trim()
                                    .is_empty();
                                segment_item(
                                    SharedString::from(format!("fspec-{}", preset.label())),
                                    preset.label(),
                                    custom_empty && shell.font_preview_preset == preset,
                                    p,
                                )
                                .on_click(cx.listener(move |this, _, window, cx| {
                                    this.set_font_preview_preset(preset, window, cx);
                                }))
                            },
                        )))
                        .child(
                            h_flex()
                                .gap(px(10.0))
                                .items_center()
                                .child(
                                    div().w(px(124.0)).child(
                                        Slider::new(&shell.font_preview_slider)
                                            .horizontal()
                                            .bg(p.accent)
                                            .text_color(rgb(0xF6F6FA)),
                                    ),
                                )
                                .child(
                                    div()
                                        .w(px(36.0))
                                        .text_right()
                                        .text_xs()
                                        .font_family(mono)
                                        .text_color(p.text_secondary)
                                        .child(format!("{:.0}px", shell.font_preview_size)),
                                ),
                        ),
                )
                // Hero typographic specimen canvas
                .child(
                    v_flex()
                        .w_full()
                        .px(px(20.0))
                        .py(px(22.0))
                        .gap(px(16.0))
                        .child(hero_text)
                        .child(
                            v_flex()
                                .w_full()
                                .pt(px(14.0))
                                .border_t_1()
                                .border_color(p.hairline)
                                .gap(px(4.0))
                                .child(alpha_line)
                                .child(num_line),
                        ),
                )
                // Custom live text input bar
                .child(
                    div()
                        .w_full()
                        .px(px(12.0))
                        .py(px(9.0))
                        .border_t_1()
                        .border_color(p.hairline)
                        .bg(p.bg_chrome)
                        .child(veyra_input(
                            "font-specimen-input",
                            &shell.font_preview_input,
                            Some(IconName::ALargeSmall),
                            window,
                            cx,
                            p,
                        )),
                ),
        )
}

// ---------- Visual Helpers ----------

fn active_specimen_text(shell: &VeyraShell, cx: &App) -> String {
    let custom = shell.font_preview_input.read(cx).value();
    if custom.trim().is_empty() {
        shell.font_preview_preset.sample().to_string()
    } else {
        custom.to_string()
    }
}

fn specimen_tile(
    glyph: &'static str,
    font_family: Option<&str>,
    size_px: f32,
    selected: bool,
    dimmed: bool,
    p: &veyra_theme::VeyraPalette,
) -> Div {
    let radius = if size_px >= 40.0 { 11.0 } else { 6.0 };
    let text_px = if size_px >= 40.0 { 25.0 } else { 13.5 };
    let bg = if selected {
        p.accent_wash
    } else if size_px >= 40.0 {
        p.bg_surface
    } else {
        p.bg_control
    };
    let border = if selected {
        p.accent_border
    } else if size_px >= 40.0 {
        p.border_control
    } else {
        p.hairline
    };
    let fg = if dimmed {
        p.text_muted
    } else if selected {
        p.accent
    } else {
        p.text_primary
    };

    let mut label = div()
        .text_size(px(text_px))
        .font_weight(FontWeight::MEDIUM)
        .text_color(fg)
        .child(glyph);
    if let Some(fam) = font_family {
        label = label.font_family(SharedString::from(fam.to_string()));
    }

    div()
        .size(px(size_px))
        .rounded(px(radius))
        .bg(bg)
        .border_1()
        .border_color(border)
        .flex()
        .items_center()
        .justify_center()
        .flex_shrink_0()
        .overflow_hidden()
        .child(label)
}

fn filter_pill(
    id: impl Into<ElementId>,
    label: String,
    active: bool,
    p: &veyra_theme::VeyraPalette,
) -> Stateful<Div> {
    let bg = if active {
        p.bg_selected
    } else {
        hsla(0., 0., 0., 0.)
    };
    let fg = if active { p.text_primary } else { p.text_muted };
    let hover_bg = p.bg_hover;
    let hover_fg = p.text_primary;

    div()
        .id(id)
        .px(px(8.0))
        .py(px(3.0))
        .rounded(px(5.0))
        .bg(bg)
        .text_xs()
        .text_color(fg)
        .cursor_pointer()
        .hover(move |s| s.bg(hover_bg).text_color(hover_fg))
        .child(label)
}

fn weight_label(weight: u16) -> &'static str {
    match weight {
        0..=150 => "Thin",
        151..=250 => "ExtraLight",
        251..=350 => "Light",
        351..=450 => "Regular",
        451..=550 => "Medium",
        551..=650 => "SemiBold",
        651..=750 => "Bold",
        751..=850 => "ExtraBold",
        _ => "Black",
    }
}

fn format_subset_label(raw: &str) -> String {
    match raw.to_lowercase().as_str() {
        "arabic" => "Persian / Arabic".into(),
        "latin" => "Latin".into(),
        "latin-ext" => "Latin Ext".into(),
        "cyrillic" => "Cyrillic".into(),
        "cyrillic-ext" => "Cyrillic Ext".into(),
        "greek" => "Greek".into(),
        "nerd-icons" => "Nerd Icons".into(),
        other => {
            let mut chars = other.chars();
            match chars.next() {
                Some(first) => format!("{}{}", first.to_uppercase(), chars.as_str()),
                None => String::new(),
            }
        }
    }
}
