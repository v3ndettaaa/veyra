use crate::shell::VeyraShell;
use crate::state::{ConfirmAction, ConfirmDialog, PackageFilterMode, source_badge_tint};
use crate::widgets::{
    BtnTone, app_icon_view, empty_state, meta_row, section_heading, segment_item, segmented_track,
    tag, veyra_btn, veyra_icon_btn, veyra_input,
};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{Icon, IconName, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use std::collections::BTreeSet;
use veyra_core::format_bytes;
use veyra_packages::{PackageSource, build_remove_action, build_upgrade_action};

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
        .filter(|pkg| {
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
        .take(250)
        .cloned()
        .collect();

    let selected = shell
        .selected_pkg_id
        .as_ref()
        .and_then(|id| shell.packages.packages.iter().find(|pkg| &pkg.id == id))
        .or_else(|| filtered.first())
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
                        .overflow_y_scrollbar()
                        .id("pkg-list-scroll")
                        .child(if filtered.is_empty() {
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
                        } else {
                            let mut rows = v_flex().w_full().gap(px(1.0));
                            for pkg in &filtered {
                                let is_sel = selected.as_ref().is_some_and(|s| s.id == pkg.id);
                                let (bg, fg) = source_badge_tint(pkg.source, p);
                                let pkg_id = pkg.id.clone();

                                rows = rows.child(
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
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.select_package(&pkg_id, cx);
                                        }))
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
                            rows.into_any_element()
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
                        .when(
                            pkg.source == PackageSource::Flatpak
                                && !shell.selected_flatpak_perms.is_empty(),
                            |el| {
                                let mut box_el = v_flex().w_full().gap(px(3.0));
                                for line in shell.selected_flatpak_perms.iter().take(20) {
                                    box_el = box_el.child(
                                        div()
                                            .text_xs()
                                            .font_family(mono.clone())
                                            .text_color(p.text_secondary)
                                            .truncate()
                                            .child(line.clone()),
                                    );
                                }
                                el.child(
                                    v_flex()
                                        .w_full()
                                        .gap(px(6.0))
                                        .child(section_heading("Flatpak sandbox permissions", p))
                                        .child(
                                            div()
                                                .p(px(10.0))
                                                .rounded(px(6.0))
                                                .bg(p.bg_input)
                                                .border_1()
                                                .border_color(p.hairline)
                                                .child(box_el),
                                        ),
                                )
                            },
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
            for upd in &shell.pending_updates {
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
            list
        })
}
