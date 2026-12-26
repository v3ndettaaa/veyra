use crate::shell::VeyraShell;
use crate::state::{ConfirmAction, ConfirmDialog, source_badge_tint};
use crate::widgets::{
    BtnTone, app_icon_view, empty_state, meta_row, section_heading, segment_item, segmented_track,
    tag, veyra_btn, veyra_icon_btn, veyra_input,
};
use gpui_kit::component::scroll::{ScrollableElement as _, Scrollbar};
use gpui_kit::component::{IconName, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use std::ops::Range;
use std::path::PathBuf;
use veyra_packages::{
    PackageSource, StoreApp, StoreCategory, StoreSourceFilter, build_install_action,
    build_remove_action,
};

pub fn render_discover(
    shell: &VeyraShell,
    window: &Window,
    cx: &mut Context<VeyraShell>,
) -> impl IntoElement {
    let p = shell.palette;
    let (list_width, inset) = crate::widgets::split_widths(window);
    let query = shell.store_search.read(cx).value().trim().to_string();
    let is_searching = !query.is_empty();
    let sources = StoreSourceFilter::available_for(&shell.capabilities);

    let selected = shell
        .selected_store_app_id
        .as_ref()
        .and_then(|id| shell.store_apps.iter().find(|a| &a.id == id))
        .or_else(|| shell.store_apps.first())
        .cloned();

    let left_list: AnyElement = if shell.store_loading && shell.store_apps.is_empty() {
        empty_state(
            if is_searching {
                "Searching repositories…"
            } else {
                "Loading Discover…"
            },
            if is_searching {
                "Querying official repositories, AUR, and Flathub in parallel."
            } else {
                "Fetching popular Linux apps and metadata."
            },
            &p,
        )
        .into_any_element()
    } else if let Some(err) = &shell.store_error {
        v_flex()
            .w_full()
            .items_center()
            .gap(px(12.0))
            .child(empty_state("Could not load apps", err.clone(), &p).py(px(36.0)))
            .child(
                veyra_btn(
                    "store-retry",
                    "Retry",
                    Some(IconName::RefreshCw),
                    BtnTone::Subtle,
                    &p,
                )
                .on_click(cx.listener(|this, _, _, cx| {
                    this.refresh_discover(true, cx);
                })),
            )
            .into_any_element()
    } else if shell.store_apps.is_empty() {
        empty_state(
            "No apps found",
            if is_searching {
                "Try a shorter package name or switch the source filter to All."
            } else {
                "No curated apps are available for this source filter."
            },
            &p,
        )
        .into_any_element()
    } else {
        let rows: Vec<StoreRowData> = shell
            .store_apps
            .iter()
            .map(|app| {
                let installed = shell.packages.find_by_pkg_name(&app.pkg_name).is_some();
                let is_sel = selected.as_ref().is_some_and(|s| s.id == app.id);
                let (badge_label, badge_bg, badge_fg) = if installed {
                    ("Installed", p.success_wash, p.success)
                } else {
                    let (bg, fg) = source_badge_tint(app.source, &p);
                    let lbl = match app.source {
                        PackageSource::Flatpak => "Flathub",
                        other => other.label(),
                    };
                    (lbl, bg, fg)
                };
                let metric = format_row_metric(app);

                StoreRowData {
                    id: app.id.clone(),
                    display_name: app.display_name.clone(),
                    summary: app.summary.clone(),
                    icon_path: app.icon_path.clone(),
                    badge_label,
                    badge_bg,
                    badge_fg,
                    metric,
                    selected: is_sel,
                }
            })
            .collect();

        render_virtual_store_list(
            rows,
            &shell.store_list_scroll,
            shell.config.appearance.density.row_padding_y(),
            p,
            SharedString::from(shell.resolved_mono_font.clone()),
            cx.entity(),
        )
    };

    let footer = if shell.store_loading {
        if is_searching {
            format!("Searching \"{query}\"…")
        } else {
            format!("Loading {}…", shell.store_category.label())
        }
    } else if is_searching {
        format!(
            "{} results for \"{query}\" · {}",
            shell.store_apps.len(),
            shell.store_source_filter.label(&shell.capabilities)
        )
    } else {
        format!(
            "{} apps · {} · {}",
            shell.store_apps.len(),
            shell.store_category.label(),
            shell.store_source_filter.label(&shell.capabilities)
        )
    };

    let right_detail: AnyElement = if let Some(app) = selected {
        render_store_detail(shell, &app, cx).into_any_element()
    } else {
        empty_state(
            "Discover Linux apps",
            "Search across your distro repositories, AUR, and Flathub or browse categories on the left.",
            &p,
        )
        .into_any_element()
    };

    h_flex()
        .size_full()
        .overflow_hidden()
        // LEFT MASTER RAIL (GPU-virtualized 120fps)
        .child(
            v_flex()
                .w(px(list_width))
                .h_full()
                .flex_shrink_0()
                .overflow_hidden()
                .bg(p.bg_secondary)
                .border_r_1()
                .border_color(p.hairline)
                // Row 1: Search input + trigger + refresh, Row 2: Source switcher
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
                                    "discover-search",
                                    &shell.store_search,
                                    Some(IconName::Search),
                                    window,
                                    cx,
                                    &p,
                                )))
                                .child(
                                    veyra_icon_btn(
                                        "store-refresh-btn",
                                        IconName::RefreshCw,
                                        "Refresh catalog & search",
                                        shell.store_loading,
                                        &p,
                                    )
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.refresh_discover(true, cx);
                                    })),
                                ),
                        )
                        .child(
                            segmented_track(&p).w_full().children(sources.into_iter().map(|src| {
                                segment_item(
                                    SharedString::from(format!("store-src-{src:?}")),
                                    src.label(&shell.capabilities),
                                    shell.store_source_filter == src,
                                    &p,
                                )
                                .px(px(5.0))
                                .flex_1()
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.set_store_source_filter(src, cx);
                                }))
                            })),
                        ),
                )
                // Row 3: Category pills (when browsing) OR active search bar (when searching)
                .child(
                    h_flex()
                        .w_full()
                        .px(px(12.0))
                        .py(px(7.0))
                        .border_b_1()
                        .border_color(p.hairline)
                        .gap(px(4.0))
                        .flex_wrap()
                        .items_center()
                        .flex_shrink_0()
                        .when(!is_searching, |el| {
                            el.children(StoreCategory::ALL.into_iter().map(|cat| {
                                category_pill(
                                    SharedString::from(format!("store-cat-{}", cat.label())),
                                    cat.label(),
                                    shell.store_category == cat,
                                    &p,
                                )
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.set_store_category(cat, cx);
                                }))
                            }))
                        })
                        .when(is_searching, |el| {
                            el.justify_between()
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .text_xs()
                                        .text_color(p.text_muted)
                                        .truncate()
                                        .child(format!("Live search · \"{query}\"")),
                                )
                                .child(
                                    category_pill("store-clear-q", "Clear", false, &p).on_click(
                                        cx.listener(|this, _, window, cx| {
                                            this.clear_store_search(window, cx);
                                        }),
                                    ),
                                )
                        }),
                )
                // Virtualized app list
                .child(
                    div()
                        .flex_1()
                        .min_h_0()
                        .w_full()
                        .overflow_hidden()
                        .child(left_list),
                )
                // Quiet status footer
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
                                .child(footer),
                        ),
                ),
        )
        // RIGHT APP INSPECTOR CANVAS
        .child(
            div()
                .flex_1()
                .min_w_0()
                .h_full()
                .bg(p.bg_canvas)
                .px(px(inset))
                .py(px(28.0))
                .overflow_y_scrollbar()
                .id("store-detail-scroll")
                .child(div().w_full().max_w(px(740.0)).child(right_detail)),
        )
}

// ---------- Virtualized Master List ----------

struct StoreRowData {
    id: String,
    display_name: String,
    summary: String,
    icon_path: Option<PathBuf>,
    badge_label: &'static str,
    badge_bg: Hsla,
    badge_fg: Hsla,
    metric: Option<String>,
    selected: bool,
}

fn render_virtual_store_list(
    rows: Vec<StoreRowData>,
    scroll_handle: &UniformListScrollHandle,
    row_pad_y: f32,
    p: veyra_theme::VeyraPalette,
    mono: SharedString,
    entity: Entity<VeyraShell>,
) -> AnyElement {
    let count = rows.len();
    let row_height = (44.0 + row_pad_y * 2.0).round();

    div()
        .relative()
        .size_full()
        .child(
            uniform_list(
                "store-list-virtual",
                count,
                move |range: Range<usize>, _window: &mut Window, _cx: &mut App| {
                    let mut items = Vec::with_capacity(range.len());
                    for idx in range {
                        let Some(row) = rows.get(idx) else {
                            continue;
                        };
                        let app_id = row.id.clone();
                        let ent = entity.clone();
                        let is_sel = row.selected;

                        items.push(
                            div()
                                .w_full()
                                .h(px(row_height))
                                .px(px(8.0))
                                .py(px(1.5))
                                .child(
                                    div()
                                        .id(SharedString::from(format!("store-row-{idx}")))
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
                                                this.select_store_app(app_id.clone(), cx);
                                            });
                                        })
                                        .child(
                                            h_flex()
                                                .w_full()
                                                .gap(px(10.0))
                                                .items_center()
                                                .child(app_icon_view(
                                                    row.icon_path.as_deref(),
                                                    &row.display_name,
                                                    32.0,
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
                                                                        .text_color(p.text_primary)
                                                                        .truncate()
                                                                        .child(
                                                                            row.display_name
                                                                                .clone(),
                                                                        ),
                                                                )
                                                                .child(tag(
                                                                    row.badge_label,
                                                                    row.badge_bg,
                                                                    row.badge_fg,
                                                                )),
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
                                                                        .child(row.summary.clone()),
                                                                )
                                                                .when_some(
                                                                    row.metric.clone(),
                                                                    |el, m| {
                                                                        el.child(
                                                                            div()
                                                                                .text_size(px(11.0))
                                                                                .font_family(
                                                                                    mono.clone(),
                                                                                )
                                                                                .text_color(
                                                                                    p.text_faint,
                                                                                )
                                                                                .flex_shrink_0()
                                                                                .child(m),
                                                                        )
                                                                    },
                                                                ),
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

// ---------- Right App Store Inspector ----------

fn render_store_detail(
    shell: &VeyraShell,
    app: &StoreApp,
    cx: &mut Context<VeyraShell>,
) -> impl IntoElement {
    let p = &shell.palette;
    let (src_bg, src_fg) = source_badge_tint(app.source, p);
    let installed_pkg = shell.packages.find_by_pkg_name(&app.pkg_name).cloned();
    let is_installed = installed_pkg.is_some();
    let install_action = build_install_action(app, &shell.capabilities);
    let remove_action = installed_pkg.as_ref().and_then(build_remove_action);

    let install_cmd_preview = install_action.as_ref().map(|act| {
        let args = act
            .args
            .iter()
            .map(|a| if a.is_empty() { "\"\"".to_string() } else { a.clone() })
            .collect::<Vec<_>>()
            .join(" ");
        format!(
            "{}{} {}",
            if act.privileged { "pkexec " } else { "" },
            act.program,
            args
        )
    });

    let size_text = match (&app.download_size, &app.installed_size) {
        (Some(dl), Some(inst)) => Some(format!("{dl} download · {inst} installed")),
        (Some(dl), None) => Some(format!("{dl} download")),
        (None, Some(inst)) => Some(format!("{inst} installed")),
        (None, None) => None,
    };

    let community_signal = if let Some(monthly) = app.installs_last_month {
        Some(format!(
            "{} installs / month{}",
            format_thousands(monthly),
            if app.verified { " · Verified publisher" } else { "" }
        ))
    } else {
        app.votes.map(|votes| {
            format!(
                "{votes} votes · popularity {:.2}",
                app.popularity.unwrap_or(0.0)
            )
        })
    };

    let subtitle = match &app.developer {
        Some(dev) => format!("{dev} · {}", app.summary),
        None => app.summary.clone(),
    };

    let paragraphs: Vec<String> = app
        .description
        .split("\n\n")
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .take(6)
        .map(String::from)
        .collect();

    let web_label = match app.source {
        PackageSource::Flatpak => "Flathub",
        PackageSource::ArchAur => "AUR page",
        PackageSource::PacmanOfficial => "Arch repo",
        _ => "Source page",
    };

    let app_title = app.display_name.clone();
    let app_source_full = app.source.full_label();
    let app_is_aur = app.source == PackageSource::ArchAur;
    let app_out_of_date = app.out_of_date;
    let homepage = app.homepage.clone();
    let web_url = app.web_url.clone();

    v_flex()
        .w_full()
        .gap(px(24.0))
        // Hero Header + Action Bar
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
                        .child(app_icon_view(
                            app.icon_path.as_deref(),
                            &app.display_name,
                            56.0,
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
                                        .gap(px(7.0))
                                        .items_center()
                                        .flex_wrap()
                                        .child(
                                            div()
                                                .text_size(px(22.0))
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .text_color(p.text_primary)
                                                .truncate()
                                                .child(app.display_name.clone()),
                                        )
                                        .child(tag(
                                            if app.source == PackageSource::Flatpak {
                                                "Flathub"
                                            } else {
                                                app.source.label()
                                            },
                                            src_bg,
                                            src_fg,
                                        ))
                                        .when(
                                            app.verified && app.source == PackageSource::Flatpak,
                                            |el| el.child(tag("Verified", p.accent_wash, p.accent)),
                                        )
                                        .when(is_installed, |el| {
                                            el.child(tag("Installed", p.success_wash, p.success))
                                        })
                                        .when(app.out_of_date, |el| {
                                            el.child(tag("Out of date", p.warning_wash, p.warning))
                                        }),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(p.text_muted)
                                        .child(subtitle),
                                ),
                        ),
                )
                .child(
                    h_flex()
                        .w_full()
                        .gap(px(6.0))
                        .flex_wrap()
                        .when(!is_installed, |el| {
                            if let Some(act) = install_action.clone() {
                                let cmd_str = install_cmd_preview.clone().unwrap_or_default();
                                let title = app_title.clone();
                                let detail_str = match &size_text {
                                    Some(sz) => format!("{cmd_str}  ({sz})"),
                                    None => cmd_str,
                                };
                                let msg = if app_is_aur && app_out_of_date {
                                    format!(
                                        "Install from {app_source_full}. Note: this community AUR package is currently flagged out-of-date."
                                    )
                                } else if app_is_aur {
                                    format!(
                                        "Install from {app_source_full} using your AUR helper. Live build and install progress will stream in the output panel."
                                    )
                                } else {
                                    format!(
                                        "Install from {app_source_full}. Live download and install progress will stream in the output panel."
                                    )
                                };
                                el.child(
                                    veyra_btn(
                                        "store-install",
                                        "Install",
                                        Some(IconName::ArrowDown),
                                        BtnTone::Accent,
                                        p,
                                    )
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.request_confirm(
                                            ConfirmDialog {
                                                title: format!("Install {title}?"),
                                                message: msg.clone(),
                                                detail: Some(detail_str.clone()),
                                                confirm_label: "Install".into(),
                                                action: ConfirmAction::InstallPackage(act.clone()),
                                            },
                                            cx,
                                        );
                                    })),
                                )
                            } else {
                                el.child(tag(
                                    "Requires paru or yay for AUR",
                                    p.warning_wash,
                                    p.warning,
                                ))
                            }
                        })
                        .when_some(installed_pkg.clone(), |el, inst| {
                            let inst_launch = inst.clone();
                            let has_exec = inst.exec_cmd.is_some();
                            let reinstall_act = install_action.clone();
                            let reinstall_cmd = install_cmd_preview.clone().unwrap_or_default();
                            let title = app_title.clone();
                            el.when(has_exec, |e| {
                                e.child(
                                    veyra_btn(
                                        "store-launch",
                                        "Launch",
                                        Some(IconName::Play),
                                        BtnTone::Accent,
                                        p,
                                    )
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.launch_installed_package(&inst_launch, cx);
                                    })),
                                )
                            })
                            .when_some(reinstall_act, |e, act| {
                                let t = title.clone();
                                let c = reinstall_cmd.clone();
                                e.child(
                                    veyra_btn(
                                        "store-reinstall",
                                        "Reinstall",
                                        Some(IconName::ArrowDown),
                                        BtnTone::Subtle,
                                        p,
                                    )
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.request_confirm(
                                            ConfirmDialog {
                                                title: format!("Reinstall {t}?"),
                                                message: format!(
                                                    "Reinstalls or refreshes {t} from {app_source_full}."
                                                ),
                                                detail: Some(c.clone()),
                                                confirm_label: "Reinstall".into(),
                                                action: ConfirmAction::InstallPackage(act.clone()),
                                            },
                                            cx,
                                        );
                                    })),
                                )
                            })
                            .when_some(remove_action.clone(), |e, act| {
                                let t = title.clone();
                                let rm_cmd = format!(
                                    "{}{} {}",
                                    if act.privileged { "pkexec " } else { "" },
                                    act.program,
                                    act.args.join(" ")
                                );
                                e.child(
                                    veyra_btn(
                                        "store-uninstall",
                                        "Uninstall",
                                        None,
                                        BtnTone::Danger,
                                        p,
                                    )
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.request_confirm(
                                            ConfirmDialog {
                                                title: format!("Uninstall {t}?"),
                                                message: "This will uninstall the package and unneeded dependencies via your package manager.".into(),
                                                detail: Some(rm_cmd.clone()),
                                                confirm_label: "Uninstall".into(),
                                                action: ConfirmAction::UninstallPackage(
                                                    act.clone(),
                                                ),
                                            },
                                            cx,
                                        );
                                    })),
                                )
                            })
                        })
                        .when_some(homepage, |el, url| {
                            el.child(
                                veyra_btn(
                                    "store-homepage",
                                    "Website",
                                    Some(IconName::ExternalLink),
                                    BtnTone::Subtle,
                                    p,
                                )
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.open_external_url(&url, cx);
                                })),
                            )
                        })
                        .when_some(web_url, |el, url| {
                            el.child(
                                veyra_btn(
                                    "store-web-page",
                                    web_label,
                                    Some(IconName::Globe),
                                    BtnTone::Subtle,
                                    p,
                                )
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.open_external_url(&url, cx);
                                })),
                            )
                        }),
                ),
        )
        // About / Description
        .when(!paragraphs.is_empty(), |el| {
            let mut body = v_flex().w_full().gap(px(8.0));
            for para in paragraphs {
                body = body.child(
                    div()
                        .text_sm()
                        .line_height(relative(1.55))
                        .text_color(p.text_secondary)
                        .child(para),
                );
            }
            el.child(
                v_flex()
                    .w_full()
                    .gap(px(6.0))
                    .pb(px(18.0))
                    .border_b_1()
                    .border_color(p.hairline)
                    .child(section_heading("About", p))
                    .child(body),
            )
        })
        // Metadata Details
        .child(
            v_flex()
                .w_full()
                .child(section_heading("Package details", p))
                .child(meta_row(
                    "Identifier",
                    app.pkg_name.clone(),
                    true,
                    &shell.resolved_mono_font,
                    p,
                ))
                .child(meta_row(
                    "Origin",
                    format_origin_label(app.source, &app.repo_detail),
                    false,
                    &shell.resolved_mono_font,
                    p,
                ))
                .child(meta_row(
                    "Version",
                    app.version.clone(),
                    true,
                    &shell.resolved_mono_font,
                    p,
                ))
                .when_some(size_text, |el, sz| {
                    el.child(meta_row("Size", sz, true, &shell.resolved_mono_font, p))
                })
                .when_some(app.license.as_deref().map(format_license_label), |el, lic| {
                    el.child(meta_row("License", lic, false, &shell.resolved_mono_font, p))
                })
                .when_some(app.developer.clone(), |el, dev| {
                    el.child(meta_row(
                        match app.source {
                            PackageSource::ArchAur => "Maintainer",
                            PackageSource::PacmanOfficial => "Packager",
                            _ => "Developer",
                        },
                        dev,
                        false,
                        &shell.resolved_mono_font,
                        p,
                    ))
                })
                .when_some(community_signal, |el, sig| {
                    el.child(meta_row(
                        "Popularity",
                        sig,
                        false,
                        &shell.resolved_mono_font,
                        p,
                    ))
                })
                .when_some(install_cmd_preview, |el, cmd| {
                    el.child(meta_row(
                        "Command",
                        cmd,
                        true,
                        &shell.resolved_mono_font,
                        p,
                    ))
                }),
        )
        // Dependencies (when enriched via pacman -Si or AUR info)
        .when(!app.depends.is_empty(), |el| {
            let total = app.depends.len();
            let shown = total.min(18);
            el.child(
                v_flex()
                    .w_full()
                    .gap(px(8.0))
                    .child(
                        h_flex()
                            .w_full()
                            .justify_between()
                            .items_center()
                            .child(section_heading("Dependencies", p))
                            .child(tag(format!("{total}"), p.bg_control, p.text_muted)),
                    )
                    .child(
                        h_flex()
                            .w_full()
                            .gap(px(5.0))
                            .flex_wrap()
                            .children(app.depends.iter().take(shown).map(|dep| {
                                tag(dep.clone(), p.bg_control, p.text_secondary)
                            }))
                            .when(total > shown, |row| {
                                row.child(tag(
                                    format!("+{} more", total - shown),
                                    p.bg_secondary,
                                    p.text_muted,
                                ))
                            }),
                    ),
            )
        })
        // Optional add-ons (when present)
        .when(!app.opt_depends.is_empty(), |el| {
            let mut list = v_flex().w_full();
            for dep in app.opt_depends.iter().take(8) {
                list = list.child(
                    div()
                        .w_full()
                        .py(px(6.0))
                        .border_b_1()
                        .border_color(p.hairline)
                        .text_xs()
                        .text_color(p.text_secondary)
                        .child(dep.clone()),
                );
            }
            el.child(
                v_flex()
                    .w_full()
                    .gap(px(4.0))
                    .child(section_heading("Optional add-ons", p))
                    .child(list),
            )
        })
}

// ---------- Helpers ----------

fn category_pill(
    id: impl Into<ElementId>,
    label: &'static str,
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

fn format_row_metric(app: &StoreApp) -> Option<String> {
    if let Some(m) = app.installs_last_month
        && m >= 1000
    {
        return Some(format!("{}k/mo", m / 1000));
    }
    if let Some(v) = app.votes {
        return Some(format!("★ {v}"));
    }
    if app.source == PackageSource::PacmanOfficial {
        return Some(app.repo_detail.clone());
    }
    None
}

fn format_origin_label(source: PackageSource, repo_detail: &str) -> String {
    match source {
        PackageSource::ArchAur => source.full_label().to_string(),
        PackageSource::Flatpak if repo_detail.eq_ignore_ascii_case("flathub") => {
            "Flatpak (Flathub)".to_string()
        }
        _ if repo_detail.is_empty()
            || source
                .full_label()
                .to_lowercase()
                .contains(&repo_detail.to_lowercase()) =>
        {
            source.full_label().to_string()
        }
        _ => format!("{} ({repo_detail})", source.full_label()),
    }
}

fn format_license_label(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.to_lowercase().starts_with("licenseref-proprietary") {
        "Proprietary".to_string()
    } else if let Some(rest) = trimmed.strip_prefix("LicenseRef-") {
        rest.split('=').next().unwrap_or(rest).to_string()
    } else {
        trimmed.to_string()
    }
}

fn format_thousands(n: u64) -> String {
    let s = n.to_string();
    let mut out = String::with_capacity(s.len() + s.len() / 3);
    for (idx, ch) in s.chars().rev().enumerate() {
        if idx > 0 && idx % 3 == 0 {
            out.push(',');
        }
        out.push(ch);
    }
    out.chars().rev().collect()
}
