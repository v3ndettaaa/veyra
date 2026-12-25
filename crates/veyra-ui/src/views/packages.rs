use crate::shell::VeyraShell;
use crate::state::{PackageFilterMode, source_badge_tint};
use crate::widgets::{card, empty_state, filter_chip, meta_row, pill};
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::Input;
use gpui_kit::component::{IconName, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use std::collections::BTreeSet;
use veyra_core::format_bytes;
use veyra_packages::{PackageSource, build_remove_action, build_upgrade_action};

pub fn render_applications(shell: &VeyraShell, cx: &mut Context<VeyraShell>) -> impl IntoElement {
    let p = &shell.palette;
    let pad = shell.config.appearance.density.card_padding();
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

    h_flex()
        .size_full()
        .gap(px(14.0))
        .items_start()
        .child(
            v_flex()
                .flex_1()
                .min_w_0()
                .gap(px(10.0))
                // Top controls
                .child(
                    h_flex()
                        .w_full()
                        .justify_between()
                        .items_center()
                        .gap(px(10.0))
                        .child(
                            h_flex().gap(px(6.0)).children(PackageFilterMode::ALL.into_iter().map(
                                |mode| {
                                    filter_chip(
                                        SharedString::from(format!("pkg-mode-{}", mode.label())),
                                        mode.label(),
                                        shell.pkg_filter_mode == mode,
                                        p,
                                    )
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.pkg_filter_mode = mode;
                                        cx.notify();
                                    }))
                                },
                            )),
                        )
                        .child(
                            h_flex()
                                .gap(px(8.0))
                                .items_center()
                                .child(div().w(px(230.0)).child(Input::new(&shell.pkg_search).small()))
                                .child(
                                    Button::new("pkg-reload")
                                        .small()
                                        .outline()
                                        .icon(IconName::RefreshCw)
                                        .label("Reload")
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.reload_packages(cx);
                                        })),
                                ),
                        ),
                )
                // Source filter bar
                .child(
                    h_flex()
                        .gap(px(6.0))
                        .flex_wrap()
                        .child(
                            filter_chip(
                                "pkg-src-all",
                                format!("All Sources ({})", shell.packages.packages.len()),
                                shell.pkg_source_filter.is_none(),
                                p,
                            )
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.pkg_source_filter = None;
                                cx.notify();
                            })),
                        )
                        .children(sources.into_iter().map(|(src, count)| {
                            filter_chip(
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
                // Packages list
                .child(card(p, 6.0).w_full().child(if filtered.is_empty() {
                    empty_state(
                        IconName::FolderOpen,
                        "No packages matched",
                        "Try switching from GUI Apps to All Packages or clearing the search filter.",
                        p,
                    )
                } else {
                    let mut rows = v_flex().w_full().gap(px(2.0));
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
                                    p.surface_active
                                } else {
                                    hsla(0., 0., 0., 0.)
                                })
                                .hover(|s| s.bg(p.surface_hover))
                                .cursor_pointer()
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.select_package(&pkg_id, cx);
                                }))
                                .child(
                                    h_flex()
                                        .w_full()
                                        .justify_between()
                                        .items_center()
                                        .gap(px(10.0))
                                        .child(
                                            v_flex()
                                                .flex_1()
                                                .overflow_hidden()
                                                .gap(px(2.0))
                                                .child(
                                                    h_flex()
                                                        .items_center()
                                                        .gap(px(6.0))
                                                        .child(
                                                            div()
                                                                .text_sm()
                                                                .font_weight(FontWeight::MEDIUM)
                                                                .text_color(p.text_primary)
                                                                .truncate()
                                                                .child(pkg.display_name.clone()),
                                                        )
                                                        .child(pill(pkg.source.label(), bg, fg))
                                                        .when(pkg.is_gui_app, |el| {
                                                            el.child(pill("App", p.surface_active, p.text_muted))
                                                        }),
                                                )
                                                .child(
                                                    div()
                                                        .text_xs()
                                                        .text_color(p.text_muted)
                                                        .truncate()
                                                        .child(pkg.description.clone()),
                                                ),
                                        )
                                        .child(
                                            h_flex()
                                                .gap(px(12.0))
                                                .items_center()
                                                .flex_shrink_0()
                                                .child(
                                                    div()
                                                        .text_xs()
                                                        .font_family(mono.clone())
                                                        .text_color(p.text_secondary)
                                                        .child(pkg.version.clone()),
                                                )
                                                .child(
                                                    div()
                                                        .w(px(68.0))
                                                        .text_right()
                                                        .text_xs()
                                                        .font_family(mono.clone())
                                                        .text_color(p.text_muted)
                                                        .child(if pkg.size_bytes > 0 {
                                                            format_bytes(pkg.size_bytes)
                                                        } else {
                                                            "—".to_string()
                                                        }),
                                                ),
                                        ),
                                ),
                        );
                    }
                    rows
                })),
        )
        // Right Package Inspector
        .when_some(selected, |this, pkg| {
            let (bg, fg) = source_badge_tint(pkg.source, p);
            let pkg_launch = pkg.clone();
            let remove_action = build_remove_action(&pkg);

            this.child(
                card(p, pad).w(px(340.0)).flex_shrink_0().child(
                    v_flex()
                        .gap(px(12.0))
                        .child(
                            v_flex()
                                .gap(px(4.0))
                                .child(
                                    h_flex()
                                        .justify_between()
                                        .items_center()
                                        .child(
                                            div()
                                                .text_base()
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .text_color(p.text_primary)
                                                .child(pkg.display_name.clone()),
                                        )
                                        .child(pill(pkg.source.label(), bg, fg)),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(p.text_secondary)
                                        .child(pkg.description.clone()),
                                ),
                        )
                        .child(
                            h_flex()
                                .gap(px(6.0))
                                .when(pkg.exec_cmd.is_some(), |el| {
                                    el.child(
                                        Button::new("pkg-ins-launch")
                                            .small()
                                            .primary()
                                            .icon(IconName::Play)
                                            .label("Launch")
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.launch_installed_package(&pkg_launch, cx);
                                            })),
                                    )
                                })
                                .when_some(remove_action, |el, act| {
                                    el.child(
                                        Button::new("pkg-ins-remove")
                                            .small()
                                            .outline()
                                            .icon(IconName::Delete)
                                            .label("Uninstall")
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.run_upgrade_action(act.clone(), cx);
                                            })),
                                    )
                                }),
                        )
                        .child(
                            v_flex()
                                .w_full()
                                .child(meta_row("Package ID", pkg.name.clone(), true, &shell.resolved_mono_font, p))
                                .child(meta_row("Version", pkg.version.clone(), true, &shell.resolved_mono_font, p))
                                .child(meta_row("Origin", pkg.source.full_label(), false, &shell.resolved_mono_font, p))
                                .child(meta_row("Repository", pkg.repo_detail.clone(), true, &shell.resolved_mono_font, p))
                                .child(meta_row(
                                    "Installed Size",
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
                                    "Install Reason",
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
                            pkg.source == PackageSource::Flatpak && !shell.selected_flatpak_perms.is_empty(),
                            |el| {
                                let mut perm_box = v_flex()
                                    .gap(px(3.0))
                                    .p(px(8.0))
                                    .rounded(px(6.0))
                                    .bg(p.surface_elevated)
                                    .border_1()
                                    .border_color(p.border_subtle);
                                for line in shell.selected_flatpak_perms.iter().take(18) {
                                    perm_box = perm_box.child(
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
                                        .gap(px(6.0))
                                        .child(
                                            div()
                                                .text_xs()
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .text_color(p.text_muted)
                                                .child("FLATPAK SANDBOX PERMISSIONS"),
                                        )
                                        .child(perm_box),
                                )
                            },
                        ),
                ),
            )
        })
}

pub fn render_updates(shell: &VeyraShell, cx: &mut Context<VeyraShell>) -> impl IntoElement {
    let p = &shell.palette;
    let pad = shell.config.appearance.density.card_padding();
    let mono = SharedString::from(shell.resolved_mono_font.clone());

    let active_sources: BTreeSet<PackageSource> = shell
        .pending_updates
        .iter()
        .map(|u| u.source)
        .collect();

    v_flex()
        .w_full()
        .gap(px(12.0))
        .child(
            card(p, pad).child(
                h_flex()
                    .w_full()
                    .justify_between()
                    .items_center()
                    .gap(px(12.0))
                    .child(
                        v_flex()
                            .gap(px(4.0))
                            .child(
                                div()
                                    .text_sm()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(p.text_primary)
                                    .child(if shell.pending_updates.is_empty() {
                                        "Your system packages are up to date".to_string()
                                    } else {
                                        format!(
                                            "{} package update(s) ready across {} source(s)",
                                            shell.pending_updates.len(),
                                            active_sources.len()
                                        )
                                    }),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(p.text_muted)
                                    .child("Checks run non-destructively in the background; upgrades stream live via Polkit (pkexec)."),
                            ),
                    )
                    .child(
                        h_flex()
                            .gap(px(8.0))
                            .child(
                                Button::new("upd-check")
                                    .small()
                                    .outline()
                                    .icon(IconName::RotateCw)
                                    .label(if shell.checking_updates {
                                        "Checking…"
                                    } else {
                                        "Check All"
                                    })
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.trigger_check_updates(cx);
                                    })),
                            )
                            .children(active_sources.iter().filter_map(|&src| {
                                let act = build_upgrade_action(src, &shell.capabilities)?;
                                Some(
                                    Button::new(SharedString::from(format!("upd-run-{}", src.label())))
                                        .small()
                                        .primary()
                                        .label(format!("Upgrade {}", src.label()))
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.run_upgrade_action(act.clone(), cx);
                                        })),
                                )
                            })),
                    ),
            ),
        )
        .child(card(p, 8.0).w_full().child(if shell.pending_updates.is_empty() {
            empty_state(
                IconName::CircleCheck,
                "Everything is current",
                "Press Check All to poll official repos, AUR, Flatpak, and Snap for new releases.",
                p,
            )
        } else {
            let mut list = v_flex().w_full().gap(px(2.0));
            for upd in &shell.pending_updates {
                let (bg, fg) = source_badge_tint(upd.source, p);
                list = list.child(
                    h_flex()
                        .w_full()
                        .px(px(10.0))
                        .py(px(7.0))
                        .rounded(px(6.0))
                        .justify_between()
                        .items_center()
                        .hover(|s| s.bg(p.surface_hover))
                        .child(
                            h_flex()
                                .gap(px(8.0))
                                .items_center()
                                .child(
                                    div()
                                        .text_sm()
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(p.text_primary)
                                        .child(upd.name.clone()),
                                )
                                .child(pill(upd.source.label(), bg, fg)),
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
        }))
}
