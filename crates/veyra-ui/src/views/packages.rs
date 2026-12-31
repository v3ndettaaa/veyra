use crate::shell::VeyraShell;
use crate::state::{ConfirmAction, ConfirmDialog, PackageFilterMode, source_badge_tint};
use crate::widgets::{
    BtnTone, app_icon_view, empty_state, meta_row, section_heading, segment_item, segmented_track,
    status_dot, tag, veyra_btn, veyra_btn_sm, veyra_icon_btn, veyra_input, veyra_toggle,
};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{Icon, IconName, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use std::collections::BTreeSet;
use veyra_core::format_bytes;
use veyra_packages::{
    FlatpakPermGroup, PackageSource, SelfUpdateTarget, VeyraUpdateStatus, build_remove_action,
    build_upgrade_action,
};

pub fn render_applications(
    shell: &VeyraShell,
    window: &Window,
    cx: &mut Context<VeyraShell>,
) -> impl IntoElement {
    let p = &shell.palette;
    let mono = SharedString::from(shell.resolved_mono_font.clone());
    let query = shell.pkg_search.read(cx).value().to_lowercase();

    let filtered: Vec<_> = shell
        .packages
        .packages
        .iter()
        .enumerate()
        .filter(|(_, pkg)| {
            let mode_ok = match shell.pkg_filter_mode {
                PackageFilterMode::GuiApps => pkg.is_gui_app,
                PackageFilterMode::ExplicitOnly => pkg.explicit,
                PackageFilterMode::AllPackages => true,
            };
            if !mode_ok {
                return false;
            }
            if let Some(src) = shell.pkg_source_filter
                && pkg.source != src
            {
                return false;
            }
            if query.is_empty() {
                return true;
            }
            pkg.display_name.to_lowercase().contains(&query)
                || pkg.name.to_lowercase().contains(&query)
                || pkg.description.to_lowercase().contains(&query)
        })
        .map(|(index, _)| index)
        .collect();

    let selected = shell
        .selected_pkg_id
        .as_ref()
        .and_then(|id| shell.packages.packages.iter().find(|pkg| &pkg.id == id))
        .or_else(|| filtered.first().map(|i| &shell.packages.packages[*i]))
        .cloned();

    let sources: Vec<(PackageSource, usize)> = shell
        .packages
        .counts_by_source
        .iter()
        .map(|(&s, &c)| (s, c))
        .collect();

    let (list_width, inset) = crate::widgets::split_widths(window);
    h_flex()
        .size_full()
        .overflow_hidden()
        // LEFT MASTER LIST (Lycoris 3-column proportion)
        .child(
            v_flex()
                .w(px(list_width))
                .h_full()
                .flex_shrink_0()
                .overflow_hidden()
                .bg(p.bg_secondary)
                .border_r_1()
                .border_color(p.hairline)
                // Header bar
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
                                .gap(px(6.0))
                                .items_center()
                                .child(
                                    div().flex_1().min_w_0().child(veyra_input(
                                        "pkg-search-box",
                                        &shell.pkg_search,
                                        Some(IconName::Search),
                                        window,
                                        cx,
                                        p,
                                    )),
                                )
                                .child(
                                    veyra_icon_btn("pkg-reload", IconName::RefreshCw, "Refresh packages", false, p)
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.reload_packages(cx);
                                        })),
                                ),
                        )
                        .child(
                            segmented_track(p).w_full().children(PackageFilterMode::ALL.into_iter().map(
                                |mode| {
                                    segment_item(
                                        SharedString::from(format!("pkg-m-{}", mode.label())),
                                        mode.label(),
                                        shell.pkg_filter_mode == mode,
                                        p,
                                    )
                                    .flex_1()
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.pkg_filter_mode = mode;
                                        cx.notify();
                                    }))
                                },
                            )),
                        ),
                )
                // Subtle source filter strip
                .child(
                    h_flex()
                        .w_full()
                        .px(px(14.0))
                        .py(px(7.0))
                        .border_b_1()
                        .border_color(p.hairline)
                        .gap(px(4.0))
                        .flex_wrap()
                        .flex_shrink_0()
                        .child(
                            source_tab(
                                "pkg-src-all",
                                format!("All ({})", shell.packages.packages.len()),
                                shell.pkg_source_filter.is_none(),
                                p,
                            )
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.pkg_source_filter = None;
                                cx.notify();
                            })),
                        )
                        .children(sources.into_iter().map(|(src, count)| {
                            source_tab(
                                SharedString::from(format!("pkg-src-{}", src.label())),
                                format!("{} ({})", src.label(), count),
                                shell.pkg_source_filter == Some(src),
                                p,
                            )
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.pkg_source_filter = Some(src);
                                cx.notify();
                            }))
                        })),
                )
                // Scrollable rows
                .child(
                    div()
                        .flex_1()
                        .min_h_0()
                        .w_full()
                        .p(px(8.0))
                        .overflow_hidden()
                        .child(if filtered.is_empty() {
                            if shell.packages_loading && shell.packages.packages.is_empty() {
                                crate::widgets::loading_rows("Loading applications…", p, shell.config.general.reduce_motion)
                                .into_any_element()
                            } else {
                                let q_for_discover = query.clone();
                                v_flex()
                                    .w_full()
                                    .items_center()
                                    .gap(px(12.0))
                                    .child(empty_state(
                                        "No installed apps match",
                                        "Switch from GUI Apps to All Packages, or search repositories to install it.",
                                        p,
                                    ).py(px(36.0)))
                                    .when(!q_for_discover.is_empty(), |el| {
                                        el.child(
                                            veyra_btn(
                                                "pkg-jump-discover",
                                                format!("Search \"{q_for_discover}\" in Discover"),
                                                Some(IconName::Globe),
                                                BtnTone::Accent,
                                                p,
                                            )
                                            .on_click(cx.listener(move |this, _, window, cx| {
                                                this.open_discover_with_query(
                                                    q_for_discover.clone(),
                                                    window,
                                                    cx,
                                                );
                                            })),
                                        )
                                    })
                                    .into_any_element()
                            }
                        } else {
                            let entity = cx.entity();
                            let mono = mono.clone();
                            let selected = selected.clone();
                            let list = uniform_list("pkg-rows", filtered.len(), move |range: std::ops::Range<usize>, _: &mut Window, cx: &mut App| {
                                let shell = entity.read(cx);
                                let p = &shell.palette;
                                let units_source = &shell.packages.packages;
                                let mut rows = Vec::with_capacity(range.len());
                                for index in range {
                                    let Some(pkg) = units_source.get(filtered[index]) else { continue };
                                    let ent = entity.clone();
                                    let is_sel = selected.as_ref().is_some_and(|s| s.id == pkg.id);
                                    let (bg, fg) = source_badge_tint(pkg.source, p);
                                    let pkg_id = pkg.id.clone();

                                    rows.push(
                                        div()
                                            .id(SharedString::from(format!("pkg-row-{}", pkg.id)))
                                            .w_full()
                                            .px(px(10.0))
                                            .py(px(shell.config.appearance.density.row_padding_y()))
                                            .rounded(px(6.0))
                                            .bg(if is_sel {
                                                p.accent_wash
                                            } else {
                                                hsla(0., 0., 0., 0.)
                                            })
                                            .hover(|s| {
                                                s.bg(if is_sel {
                                                    p.accent_wash_hover
                                                } else {
                                                    p.bg_hover
                                                })
                                            })
                                            .cursor_pointer()
                                            .on_click(move |_, _, cx| {
                                                ent.update(cx, |this, cx| this.select_package(&pkg_id, cx));
                                            })
                                            .child(
                                                h_flex()
                                                    .w_full()
                                                    .gap(px(10.0))
                                                    .items_center()
                                                    .child(app_icon_view(
                                                        pkg.icon_path.as_deref(),
                                                        &pkg.display_name,
                                                            28.0,
                                                        p,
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
                                                                    .gap(px(8.0))
                                                                    .child(
                                                                        div()
                                                                            .flex_1()
                                                                            .min_w_0()
                                                                            .text_sm()
                                                                            .font_weight(FontWeight::MEDIUM)
                                                                            .text_color(p.text_primary)
                                                                            .truncate()
                                                                            .child(pkg.display_name.clone()),
                                                                    )
                                                                    .child(tag(pkg.source.label(), bg, fg)),
                                                            )
                                                            .child(
                                                                h_flex()
                                                                    .w_full()
                                                                    .justify_between()
                                                                    .items_center()
                                                                    .gap(px(8.0))
                                                                    .child(
                                                                        div()
                                                                            .flex_1()
                                                                            .min_w_0()
                                                                            .text_xs()
                                                                            .text_color(p.text_muted)
                                                                            .truncate()
                                                                            .child(pkg.description.clone()),
                                                                    )
                                                                    .child(
                                                                        div()
                                                                            .text_xs()
                                                                            .font_family(mono.clone())
                                                                            .text_color(p.text_muted)
                                                                            .flex_shrink_0()
                                                                            .child(if pkg.size_bytes > 0 {
                                                                                format_bytes(pkg.size_bytes)
                                                                            } else {
                                                                                pkg.version.clone()
                                                                            }),
                                                                    ),
                                                            ),
                                                    ),
                                            ),
                                    );
                                }
                                rows
                            }).size_full().track_scroll(&shell.pkg_scroll);
                            div().relative().size_full().child(list)
                                .child(gpui_kit::component::scroll::Scrollbar::vertical(&shell.pkg_scroll))
                                .into_any_element()
                        }),
                ),
        )
        // RIGHT OPEN CENTERED DETAIL CANVAS
        .child(
            div()
                .flex_1()
                .min_w_0()
                .h_full()
                .bg(p.bg_canvas)
                .px(px(inset))
                .py(px(28.0))
                .overflow_y_scrollbar()
                .id("pkg-inspector-scroll")
                .child(
                    div()
                        .w_full()
                        .flex()
                        .child(if let Some(pkg) = selected {
                    let (bg, fg) = source_badge_tint(pkg.source, p);
                    let pkg_launch = pkg.clone();
                    let remove_action = build_remove_action(&pkg);

                    v_flex()
                        .w_full()
                        .max_w(px(660.0))
                        .gap(px(22.0))
                        .pb(px(28.0))
                        .child(
                            v_flex()
                                .gap(px(10.0))
                                .pb(px(18.0))
                                .border_b_1()
                                .border_color(p.hairline)
                                .child(
                                    h_flex()
                                        .justify_between()
                                        .items_center()
                                        .gap(px(12.0))
                                        .child(
                                            h_flex()
                                                .flex_1()
                                                .min_w_0()
                                                .gap(px(14.0))
                                                .items_center()
                                                .child(app_icon_view(
                                                    pkg.icon_path.as_deref(),
                                                    &pkg.display_name,
                                                            52.0,
                                                    p,
                                                ))
                                                .child(
                                                    v_flex()
                                                        .flex_1()
                                                        .min_w_0()
                                                        .gap(px(3.0))
                                                        .child(
                                                            div()
                                                                .text_size(px(21.0))
                                                                .font_weight(FontWeight::SEMIBOLD)
                                                                .text_color(p.text_primary)
                                                                .truncate()
                                                                .child(pkg.display_name.clone()),
                                                        )
                                                        .child(
                                                            div()
                                                                .text_xs()
                                                                .text_color(p.text_secondary)
                                                                .child(pkg.description.clone()),
                                                        ),
                                                ),
                                        )
                                        .child(tag(pkg.source.label(), bg, fg)),
                                )
                                .child(
                                    h_flex()
                                        .gap(px(6.0))
                                        .pt(px(2.0))
                                        .when(pkg.exec_cmd.is_some(), |el| {
                                            el.child(
                                                veyra_btn(
                                                    "pkg-ins-run",
                                                    "Launch",
                                                    Some(IconName::Play),
                                                    BtnTone::Accent,
                                                    p,
                                                )
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    this.launch_installed_package(&pkg_launch, cx);
                                                })),
                                            )
                                        })
                                        .when_some(remove_action, |el, act| {
                                            let pkg_title = pkg.display_name.clone();
                                            let pkg_cmd = format!(
                                                "{}{} {}",
                                                if act.privileged { "pkexec " } else { "" },
                                                act.program,
                                                act.args.join(" ")
                                            );
                                            el.child(
                                                veyra_btn(
                                                    "pkg-ins-del",
                                                    "Uninstall",
                                                    None,
                                                    BtnTone::Danger,
                                                    p,
                                                )
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    this.request_confirm(
                                                        ConfirmDialog {
                                                            title: format!("Uninstall {pkg_title}?"),
                                                            message: "This will uninstall the package and any unneeded dependencies via your system package manager.".into(),
                                                            detail: Some(pkg_cmd.clone()),
                                                            confirm_label: "Uninstall".into(),
                                                            action: ConfirmAction::UninstallPackage(
                                                                act.clone(),
                                                            ),
                                                        },
                                                        cx,
                                                    );
                                                })),
                                            )
                                        }),
                                ),
                        )
                        .child(
                            v_flex()
                                .w_full()
                            .child(section_heading("Package details", p))
                                .child(meta_row("Identifier", pkg.name.clone(), true, &shell.resolved_mono_font, p))
                                .child(meta_row("Version", pkg.version.clone(), true, &shell.resolved_mono_font, p))
                                .child(meta_row("Origin", pkg.source.full_label(), false, &shell.resolved_mono_font, p))
                                .child(meta_row("Repository", pkg.repo_detail.clone(), true, &shell.resolved_mono_font, p))
                                .child(meta_row(
                                    "Installed size",
                                    if pkg.size_bytes > 0 {
                                        format_bytes(pkg.size_bytes)
                                    } else {
                                        "Managed by runtime".into()
                                    },
                                    true,
                                    &shell.resolved_mono_font,
                                    p,
                                ))
                                .child(meta_row(
                                    "Reason",
                                    if pkg.explicit { "Explicit" } else { "Dependency" },
                                    false,
                                    &shell.resolved_mono_font,
                                    p,
                                ))
                                .when_some(pkg.install_date.clone(), |el, dt| {
                                    el.child(meta_row("Installed", dt, false, &shell.resolved_mono_font, p))
                                }),
                        )
                        .when(pkg.source == PackageSource::Flatpak, |el| {
                            let app_id = pkg.name.clone();
                            let disp_name = pkg.display_name.clone();
                            let report = shell
                                .selected_flatpak_report
                                .as_ref()
                                .filter(|r| r.app_id == pkg.name);

                            let mut sec = v_flex().w_full().gap(px(14.0));
                            let header = h_flex()
                                .w_full()
                                .justify_between()
                                .items_center()
                                .gap(px(10.0))
                                .child(
                                    h_flex()
                                        .gap(px(8.0))
                                        .items_center()
                                        .child(section_heading("Sandbox permissions", p))
                                        .when_some(
                                            report.filter(|r| r.modified_count > 0),
                                            |r_el, rep| {
                                                r_el.child(tag(
                                                    format!("{} modified", rep.modified_count),
                                                    p.accent_wash,
                                                    p.accent,
                                                ))
                                            },
                                        ),
                                )
                                .when(
                                    report.is_some_and(|r| r.has_any_user_overrides),
                                    |r_el| {
                                        let aid = app_id.clone();
                                        let dname = disp_name.clone();
                                        r_el.child(
                                            veyra_btn_sm(
                                                "fp-reset-perms",
                                                "Reset defaults",
                                                Some(IconName::RotateCw),
                                                BtnTone::Subtle,
                                                p,
                                            )
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.request_confirm(
                                                    ConfirmDialog {
                                                        title: format!(
                                                            "Reset sandbox permissions for {dname}?"
                                                        ),
                                                        message: "Clears all custom per-user Flatpak overrides and restores this app's default permissions.".into(),
                                                        detail: Some(aid.clone()),
                                                        confirm_label: "Reset defaults".into(),
                                                        action: ConfirmAction::ResetFlatpakPermissions {
                                                            app_id: aid.clone(),
                                                            display_name: dname.clone(),
                                                        },
                                                    },
                                                    cx,
                                                );
                                            })),
                                        )
                                    },
                                );

                            sec = sec.child(header);

                            if let Some(rep) = report {
                                for group in [
                                    FlatpakPermGroup::SystemHardware,
                                    FlatpakPermGroup::Filesystem,
                                ] {
                                    let group_items: Vec<_> = rep
                                        .items
                                        .iter()
                                        .filter(|i| i.key.group() == group)
                                        .collect();
                                    let count = group_items.len();
                                    let mut card = v_flex()
                                        .w_full()
                                        .rounded(px(8.0))
                                        .bg(p.bg_secondary)
                                        .border_1()
                                        .border_color(p.hairline)
                                        .overflow_hidden();

                                    for (idx, item) in group_items.into_iter().enumerate() {
                                        let key = item.key;
                                        let enabled = item.enabled;
                                        let aid = app_id.clone();
                                        card = card.child(
                                            h_flex()
                                                .w_full()
                                                .px(px(12.0))
                                                .py(px(9.0))
                                                .when(idx + 1 < count, |r| {
                                                    r.border_b_1().border_color(p.hairline)
                                                })
                                                .hover(|s| s.bg(p.bg_hover))
                                                .justify_between()
                                                .items_center()
                                                .gap(px(12.0))
                                                .child(
                                                    v_flex()
                                                        .flex_1()
                                                        .min_w_0()
                                                        .gap(px(1.5))
                                                        .child(
                                                            h_flex()
                                                                .gap(px(6.0))
                                                                .items_center()
                                                                .child(
                                                                    div()
                                                                        .text_xs()
                                                                        .font_weight(FontWeight::MEDIUM)
                                                                        .text_color(p.text_primary)
                                                                        .child(key.label()),
                                                                )
                                                                .when(item.read_only, |r| {
                                                                    r.child(tag(
                                                                        "Read-only",
                                                                        p.bg_control,
                                                                        p.text_muted,
                                                                    ))
                                                                })
                                                                .when(item.overridden, |r| {
                                                                    r.child(tag(
                                                                        "Modified",
                                                                        p.accent_wash,
                                                                        p.accent,
                                                                    ))
                                                                }),
                                                        )
                                                        .child(
                                                            div()
                                                                .text_xs()
                                                                .text_color(p.text_muted)
                                                                .truncate()
                                                                .child(key.description()),
                                                        ),
                                                )
                                                .child(
                                                    veyra_toggle(
                                                        SharedString::from(format!(
                                                            "fp-perm-{}-{idx}",
                                                            group.label()
                                                        )),
                                                        enabled,
                                                        p,
                                                    )
                                                    .aria_label(key.label())
                                                    .on_click(cx.listener(
                                                        move |this, _, _, cx| {
                                                            this.toggle_flatpak_permission(
                                                                aid.clone(),
                                                                key,
                                                                !enabled,
                                                                cx,
                                                            );
                                                        },
                                                    )),
                                                ),
                                        );
                                    }

                                    sec = sec.child(
                                        v_flex()
                                            .w_full()
                                            .gap(px(6.0))
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .font_weight(FontWeight::MEDIUM)
                                                    .text_color(p.text_muted)
                                                    .child(group.label()),
                                            )
                                            .child(card),
                                    );
                                }

                                if !rep.custom_paths.is_empty() {
                                    let mut tags_row =
                                        h_flex().w_full().gap(px(5.0)).flex_wrap();
                                    for path in rep.custom_paths.iter().take(12) {
                                        tags_row = tags_row.child(tag(
                                            path.clone(),
                                            p.bg_control,
                                            p.text_secondary,
                                        ));
                                    }
                                    sec = sec.child(
                                        v_flex()
                                            .w_full()
                                            .gap(px(6.0))
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .font_weight(FontWeight::MEDIUM)
                                                    .text_color(p.text_muted)
                                                    .child("Additional app paths"),
                                            )
                                            .child(tags_row),
                                    );
                                }

                                sec = sec.child(
                                    div()
                                        .text_xs()
                                        .text_color(p.text_muted)
                                        .child("Changes are saved per user via flatpak override and take effect the next time this app starts."),
                                );
                            } else {
                                sec = sec.child(
                                    div()
                                        .text_xs()
                                        .text_color(p.text_muted)
                                        .child("Reading Flatpak sandbox permissions…"),
                                );
                            }

                            el.child(sec)
                        })
                        .into_any_element()
                } else if shell.packages_loading && shell.packages.packages.is_empty() {
                    empty_state(
                        "Loading installed packages…",
                        "Details and sandbox permissions will appear in a moment.",
                        p,
                    )
                    .into_any_element()
                } else {
                    empty_state(
                        "No package selected",
                        "Select an application or package on the left to inspect its details.",
                        p,
                    )
                    .into_any_element()
                }),
                ),
        )
}

fn source_tab(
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

pub fn render_updates(shell: &VeyraShell, cx: &mut Context<VeyraShell>) -> impl IntoElement {
    let p = &shell.palette;
    let mono = SharedString::from(shell.resolved_mono_font.clone());

    let active_sources: BTreeSet<PackageSource> =
        shell.pending_updates.iter().map(|u| u.source).collect();

    v_flex()
        .w_full()
        .max_w(px(900.0))
        .mx_auto()
        .gap(px(22.0))
        // Clean editorial header
        .child(
            h_flex()
                .w_full()
                .pb(px(16.0))
                .border_b_1()
                .border_color(p.hairline)
                .justify_between()
                .items_end()
                .gap(px(16.0))
                .child(
                    v_flex()
                        .gap(px(4.0))
                        .child(
                            div()
                                .text_size(px(23.0))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(p.text_primary)
                                .child("Updates"),
                        )
                        .child(div().text_size(rems(0.82)).text_color(p.text_muted).child(
                            if shell.pending_updates.is_empty() {
                                "Check installed packages across your enabled sources.".to_string()
                            } else {
                                format!(
                                    "Available updates: {}   ·   Sources: {}",
                                    shell.pending_updates.len(),
                                    active_sources.len()
                                )
                            },
                        )),
                )
                .child(
                    h_flex()
                        .gap(px(6.0))
                        .flex_wrap()
                        .child(
                            veyra_btn(
                                "upd-check",
                                if shell.checking_updates {
                                    "Checking…"
                                } else {
                                    "Check all"
                                },
                                Some(IconName::RotateCw),
                                BtnTone::Subtle,
                                p,
                            )
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.trigger_check_updates(cx);
                            })),
                        )
                        .children(active_sources.iter().filter_map(|&src| {
                            let act = build_upgrade_action(src, &shell.capabilities)?;
                            Some(
                                veyra_btn(
                                    SharedString::from(format!("upd-run-{}", src.label())),
                                    format!("Upgrade {}", src.label()),
                                    None,
                                    BtnTone::Accent,
                                    p,
                                )
                                .on_click(cx.listener(
                                    move |this, _, _, cx| {
                                        this.run_upgrade_action(act.clone(), cx);
                                    },
                                )),
                            )
                        })),
                ),
        )
        // Optional Veyra self-update highlight banner when a newer GitHub release is available
        .when_some(shell.veyra_update_installed_tag.clone(), |el, tag_str| {
            el.child(
                h_flex()
                    .w_full()
                    .px(px(14.0))
                    .py(px(12.0))
                    .rounded(px(8.0))
                    .bg(p.success_wash)
                    .border_1()
                    .border_color(p.success)
                    .justify_between()
                    .items_center()
                    .gap(px(12.0))
                    .child(
                        h_flex()
                            .gap(px(9.0))
                            .items_center()
                            .child(status_dot(p.success))
                            .child(
                                v_flex()
                                    .gap(px(2.0))
                                    .child(
                                        div()
                                            .text_sm()
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(p.text_primary)
                                            .child(format!("Veyra {tag_str} installed")),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(p.text_secondary)
                                            .child("Restart Veyra to switch to the updated version."),
                                    ),
                            ),
                    )
                    .child(
                        veyra_btn(
                            "upd-restart-veyra",
                            "Restart Veyra",
                            Some(IconName::RotateCw),
                            BtnTone::Accent,
                            p,
                        )
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.restart_veyra(cx);
                        })),
                    ),
            )
        })
        .when_some(
            shell
                .veyra_update_status
                .as_ref()
                .filter(|_| shell.veyra_update_installed_tag.is_none())
                .and_then(|st| match st {
                    VeyraUpdateStatus::UpdateAvailable { release, .. } => Some(release.clone()),
                    _ => None,
                }),
            |el, rel| {
                let can_self_update = matches!(
                    shell.veyra_update_target,
                    SelfUpdateTarget::UserWritable(_)
                ) && rel.archive_url.is_some();
                let notes_url = rel.html_url.clone();
                let rel_install = rel.clone();
                el.child(
                    h_flex()
                        .w_full()
                        .px(px(14.0))
                        .py(px(12.0))
                        .rounded(px(8.0))
                        .bg(p.accent_wash)
                        .border_1()
                        .border_color(p.accent_border)
                        .justify_between()
                        .items_center()
                        .gap(px(12.0))
                        .child(
                            h_flex()
                                .gap(px(9.0))
                                .items_center()
                                .min_w_0()
                                .child(status_dot(p.accent))
                                .child(
                                    v_flex()
                                        .min_w_0()
                                        .gap(px(2.0))
                                        .child(
                                            h_flex()
                                                .gap(px(7.0))
                                                .items_center()
                                                .child(
                                                    div()
                                                        .text_sm()
                                                        .font_weight(FontWeight::MEDIUM)
                                                        .text_color(p.text_primary)
                                                        .child(format!("Veyra {} is available", rel.tag)),
                                                )
                                                .child(tag("Self-update", p.bg_control, p.accent)),
                                        )
                                        .child(
                                            div()
                                                .text_xs()
                                                .text_color(p.text_secondary)
                                                .truncate()
                                                .child(format!(
                                                    "Current: v{} → Latest: {} (SHA-256 verified)",
                                                    env!("CARGO_PKG_VERSION"),
                                                    rel.tag
                                                )),
                                        ),
                                ),
                        )
                        .child(
                            h_flex()
                                .gap(px(6.0))
                                .items_center()
                                .flex_shrink_0()
                                .child(
                                    veyra_btn_sm(
                                        "upd-veyra-notes",
                                        "Notes",
                                        None,
                                        BtnTone::Subtle,
                                        p,
                                    )
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.open_external_url(&notes_url, cx);
                                    })),
                                )
                                .when(can_self_update, |r| {
                                    r.child(
                                        veyra_btn_sm(
                                            "upd-veyra-apply",
                                            if shell.veyra_update_installing {
                                                "Updating…"
                                            } else {
                                                "Update Veyra"
                                            },
                                            Some(IconName::ArrowDown),
                                            BtnTone::Accent,
                                            p,
                                        )
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            if !this.veyra_update_installing {
                                                this.request_confirm(
                                                    ConfirmDialog {
                                                        title: format!("Update Veyra to {}?", rel_install.tag),
                                                        message: "Downloads the official GitHub release, verifies its SHA-256 checksum, and atomically replaces your Veyra binary without changing your settings.".into(),
                                                        detail: rel_install.archive_name.clone(),
                                                        confirm_label: format!("Update to {}", rel_install.tag),
                                                        action: ConfirmAction::InstallVeyraUpdate(Box::new(rel_install.clone())),
                                                    },
                                                    cx,
                                                );
                                            }
                                        })),
                                    )
                                }),
                        ),
                )
            },
        )
        // Open hairline update rows
        .child(if shell.pending_updates.is_empty() {
            let (icon, title, description) = if shell.checking_updates {
                (
                    IconName::RefreshCw,
                    "Checking for updates…",
                    "Waiting for your package sources to respond.",
                )
            } else if shell.updates_checked {
                (
                    IconName::CircleCheck,
                    "No updates found",
                    "Your package sources reported no available updates.",
                )
            } else {
                (
                    IconName::RotateCw,
                    "Ready to check for updates",
                    "Choose Check all to look for new versions.",
                )
            };
            v_flex()
                .w_full()
                .items_center()
                .pt(px(82.))
                .child(Icon::new(icon).size(px(36.)).text_color(p.accent))
                .child(empty_state(title, description, p).py(px(14.)))
        } else {
            let mut list = v_flex().w_full();
            for upd in shell.pending_updates.iter().take(shell.visible_updates) {
                let (bg, fg) = source_badge_tint(upd.source, p);
                list = list.child(
                    h_flex()
                        .w_full()
                        .py(px(10.0))
                        .px(px(6.0))
                        .border_b_1()
                        .border_color(p.hairline)
                        .justify_between()
                        .items_center()
                        .hover(|s| s.bg(p.bg_hover))
                        .child(
                            h_flex()
                                .gap(px(8.0))
                                .items_center()
                                .child(
                                    div()
                                        .text_size(px(13.0))
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(p.text_primary)
                                        .child(upd.name.clone()),
                                )
                                .child(tag(upd.source.label(), bg, fg)),
                        )
                        .child(
                            div()
                                .text_xs()
                                .font_family(mono.clone())
                                .text_color(p.text_secondary)
                                .child(format!("{}  →  {}", upd.current_version, upd.new_version)),
                        ),
                );
            }
            let remaining = shell.pending_updates.len().saturating_sub(shell.visible_updates);
            if remaining > 0 {
                list = list.child(
                    veyra_btn_sm("more-updates", format!("Show more  ·  {remaining} remaining"), None, BtnTone::Subtle, p)
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.visible_updates += 48;
                            cx.notify();
                        })),
                );
            }
            list
        })
}
