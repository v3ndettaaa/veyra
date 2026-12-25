use crate::shell::VeyraShell;
use crate::state::AppImageFilter;
use crate::widgets::{card, empty_state, filter_chip, meta_row, pill};
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::Input;
use gpui_kit::component::switch::Switch;
use gpui_kit::component::{Icon, IconName, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use veyra_appimage::{AppImageStatus, SandboxMode, UpdateMethod};
use veyra_core::format_bytes;

pub fn render_appimages(shell: &VeyraShell, cx: &mut Context<VeyraShell>) -> impl IntoElement {
    let p = &shell.palette;
    let pad = shell.config.appearance.density.card_padding();
    let mono = SharedString::from(shell.resolved_mono_font.clone());
    let query = shell.appimage_search.read(cx).value().to_lowercase();

    let filtered: Vec<_> = shell
        .appimage_report
        .items
        .iter()
        .filter(|item| {
            let matches_tab = match shell.appimage_filter {
                AppImageFilter::All => true,
                AppImageFilter::Managed => item.status != AppImageStatus::InboxUnorganized,
                AppImageFilter::Inbox => item.status == AppImageStatus::InboxUnorganized,
                AppImageFilter::Duplicates => shell
                    .appimage_report
                    .duplicates
                    .iter()
                    .any(|g| g.family_key == item.family_key),
            };
            if !matches_tab {
                return false;
            }
            if query.is_empty() {
                return true;
            }
            item.display_name.to_lowercase().contains(&query)
                || item.path.to_string_lossy().to_lowercase().contains(&query)
                || item
                    .version
                    .as_deref()
                    .unwrap_or("")
                    .to_lowercase()
                    .contains(&query)
        })
        .cloned()
        .collect();

    let selected = shell
        .selected_appimage_id
        .as_ref()
        .and_then(|id| shell.appimage_report.items.iter().find(|i| &i.id == id))
        .or_else(|| filtered.first())
        .cloned();

    let dup_count = shell.appimage_report.duplicates.len();
    let dup_reclaim: u64 = shell
        .appimage_report
        .duplicates
        .iter()
        .map(|g| g.reclaimable_bytes)
        .sum();

    h_flex()
        .size_full()
        .gap(px(14.0))
        .items_start()
        // Left / Primary AppImage catalog column
        .child(
            v_flex()
                .flex_1()
                .min_w_0()
                .gap(px(12.0))
                // Filter toolbar
                .child(
                    h_flex()
                        .w_full()
                        .justify_between()
                        .items_center()
                        .gap(px(10.0))
                        .child(
                            h_flex().gap(px(6.0)).children(AppImageFilter::ALL.into_iter().map(
                                |f| {
                                    let count = match f {
                                        AppImageFilter::All => shell.appimage_report.items.len(),
                                        AppImageFilter::Managed => {
                                            shell.appimage_report.managed_count
                                        }
                                        AppImageFilter::Inbox => shell.appimage_report.inbox_count,
                                        AppImageFilter::Duplicates => dup_count,
                                    };
                                    filter_chip(
                                        SharedString::from(format!("ai-tab-{}", f.label())),
                                        format!("{} ({})", f.label(), count),
                                        shell.appimage_filter == f,
                                        p,
                                    )
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.appimage_filter = f;
                                        cx.notify();
                                    }))
                                },
                            )),
                        )
                        .child(
                            h_flex()
                                .gap(px(8.0))
                                .items_center()
                                .child(div().w(px(210.0)).child(Input::new(&shell.appimage_search).small()))
                                .child(
                                    Button::new("ai-rescan")
                                        .small()
                                        .outline()
                                        .icon(IconName::RefreshCw)
                                        .label("Rescan")
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.rescan_appimages(cx);
                                        })),
                                ),
                        ),
                )
                // Duplicate alert banner
                .when(dup_count > 0 && shell.appimage_filter != AppImageFilter::Managed, |this| {
                    this.child(
                        div()
                            .w_full()
                            .px(px(12.0))
                            .py(px(10.0))
                            .rounded(px(8.0))
                            .bg(p.warning_soft)
                            .border_1()
                            .border_color(p.border_subtle)
                            .child(
                                h_flex()
                                    .justify_between()
                                    .items_center()
                                    .child(
                                        h_flex()
                                            .gap(px(8.0))
                                            .items_center()
                                            .child(
                                                Icon::new(IconName::TriangleAlert)
                                                    .size(px(15.0))
                                                    .text_color(p.warning),
                                            )
                                            .child(
                                                div().text_xs().text_color(p.text_primary).child(
                                                    format!(
                                                        "Found {dup_count} app(s) with older/duplicate AppImage copies ({} reclaimable).",
                                                        format_bytes(dup_reclaim)
                                                    ),
                                                ),
                                            ),
                                    )
                                    .child(
                                        Button::new("ai-clean-dups")
                                            .xsmall()
                                            .outline()
                                            .label("Remove Old Copies")
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.clean_duplicate_appimages(cx);
                                            })),
                                    ),
                            ),
                    )
                })
                // AppImage list card
                .child(card(p, 6.0).w_full().child(if filtered.is_empty() {
                    empty_state(
                        IconName::Inbox,
                        "No AppImages match this filter",
                        "Drop .AppImage files into ~/Applications, ~/AppImages, or ~/Downloads and press Rescan.",
                        p,
                    )
                } else {
                    let mut list = v_flex().w_full().gap(px(2.0));
                    for item in &filtered {
                        let is_sel = selected.as_ref().is_some_and(|s| s.id == item.id);
                        let item_id = item.id.clone();
                        let item_for_launch = item.clone();
                        let item_for_integrate = item.clone();
                        let update_avail = shell.appimage_updates.get(&item.id);
                        let is_inbox = item.status == AppImageStatus::InboxUnorganized;

                        let (st_bg, st_fg) = match item.status {
                            AppImageStatus::Managed => (p.success_soft, p.success),
                            AppImageStatus::IntegratedExternal => (p.info_soft, p.info),
                            AppImageStatus::InboxUnorganized => (p.warning_soft, p.warning),
                        };

                        list = list.child(
                            div()
                                .id(SharedString::from(format!("ai-row-{}", item.id)))
                                .w_full()
                                .px(px(10.0))
                                .py(px(shell.config.appearance.density.row_padding_y()))
                                .rounded(px(7.0))
                                .bg(if is_sel {
                                    p.surface_active
                                } else {
                                    hsla(0., 0., 0., 0.)
                                })
                                .hover(|s| s.bg(p.surface_hover))
                                .cursor_pointer()
                                .on_click(cx.listener(move |this, _, window, cx| {
                                    this.select_appimage(&item_id, window, cx);
                                }))
                                .child(
                                    h_flex()
                                        .w_full()
                                        .justify_between()
                                        .items_center()
                                        .gap(px(10.0))
                                        .child(
                                            h_flex()
                                                .items_center()
                                                .gap(px(10.0))
                                                .flex_1()
                                                .overflow_hidden()
                                                .child(
                                                    div()
                                                        .size(px(30.0))
                                                        .rounded(px(7.0))
                                                        .bg(p.surface_elevated)
                                                        .border_1()
                                                        .border_color(p.border_subtle)
                                                        .flex()
                                                        .items_center()
                                                        .justify_center()
                                                        .flex_shrink_0()
                                                        .child(
                                                            Icon::new(if item.overrides.pinned {
                                                                IconName::StarFill
                                                            } else {
                                                                IconName::GalleryVerticalEnd
                                                            })
                                                            .size(px(14.0))
                                                            .text_color(if item.overrides.pinned {
                                                                p.warning
                                                            } else {
                                                                p.text_secondary
                                                            }),
                                                        ),
                                                )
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
                                                                        .child(item.display_name.clone()),
                                                                )
                                                                .when_some(item.version.clone(), |el, ver| {
                                                                    el.child(
                                                                        div()
                                                                            .text_xs()
                                                                            .font_family(mono.clone())
                                                                            .text_color(p.text_muted)
                                                                            .child(format!("v{ver}")),
                                                                    )
                                                                })
                                                                .child(pill(item.status.label(), st_bg, st_fg))
                                                                .when(item.supports_zsync(), |el| {
                                                                    el.child(pill("zsync Δ", p.accent_soft, p.accent))
                                                                })
                                                                .when_some(update_avail, |el, avail| {
                                                                    if !avail.up_to_date {
                                                                        el.child(pill(
                                                                            format!(
                                                                                "Update {}",
                                                                                avail.latest_version.as_deref().unwrap_or("")
                                                                            ),
                                                                            p.success_soft,
                                                                            p.success,
                                                                        ))
                                                                    } else {
                                                                        el
                                                                    }
                                                                }),
                                                        )
                                                        .child(
                                                            div()
                                                                .text_xs()
                                                                .font_family(mono.clone())
                                                                .text_color(p.text_muted)
                                                                .truncate()
                                                                .child(item.path.to_string_lossy().to_string()),
                                                        ),
                                                ),
                                        )
                                        .child(
                                            h_flex()
                                                .items_center()
                                                .gap(px(8.0))
                                                .flex_shrink_0()
                                                .child(
                                                    div()
                                                        .text_xs()
                                                        .font_family(mono.clone())
                                                        .text_color(p.text_secondary)
                                                        .child(format_bytes(item.size_bytes)),
                                                )
                                                .when(is_inbox, |el| {
                                                    let it = item_for_integrate.clone();
                                                    el.child(
                                                        Button::new(SharedString::from(format!(
                                                            "ai-int-{}",
                                                            item.id
                                                        )))
                                                        .xsmall()
                                                        .primary()
                                                        .label("Integrate")
                                                        .on_click(cx.listener(move |this, _, _, cx| {
                                                            this.integrate_appimage(it.clone(), cx);
                                                        })),
                                                    )
                                                })
                                                .child(
                                                    Button::new(SharedString::from(format!(
                                                        "ai-run-{}",
                                                        item.id
                                                    )))
                                                    .xsmall()
                                                    .outline()
                                                    .icon(IconName::Play)
                                                    .on_click(cx.listener(move |this, _, _, cx| {
                                                        this.launch_appimage(&item_for_launch, cx);
                                                    })),
                                                ),
                                        ),
                                ),
                        );
                    }
                    list
                })),
        )
        // Right Inspector Drawer (~365px wide)
        .when_some(selected, |this, item| {
            let avail = shell.appimage_updates.get(&item.id).cloned();
            let item_check = item.clone();
            let item_apply = item.clone();
            let item_launch = item.clone();
            let item_integrate = item.clone();
            let item_uninstall = item.clone();
            let item_rollback = item.clone();
            let item_save = item.clone();
            let item_pin = item.clone();
            let item_extract = item.clone();
            let has_backup = item
                .overrides
                .rollback_backup
                .as_ref()
                .is_some_and(|b| b.exists());

            this.child(
                card(p, pad).w(px(365.0)).flex_shrink_0().child(
                    v_flex()
                        .w_full()
                        .gap(px(12.0))
                        // Header
                        .child(
                            h_flex()
                                .justify_between()
                                .items_start()
                                .child(
                                    v_flex()
                                        .gap(px(3.0))
                                        .flex_1()
                                        .overflow_hidden()
                                        .child(
                                            div()
                                                .text_base()
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .text_color(p.text_primary)
                                                .truncate()
                                                .child(item.display_name.clone()),
                                        )
                                        .child(
                                            div()
                                                .text_xs()
                                                .text_color(p.text_muted)
                                                .child(
                                                    item.comment
                                                        .clone()
                                                        .unwrap_or_else(|| item.kind.label().to_string()),
                                                ),
                                        ),
                                )
                                .child(
                                    Button::new("ai-ins-pin")
                                        .xsmall()
                                        .ghost()
                                        .icon(if item.overrides.pinned {
                                            IconName::StarFill
                                        } else {
                                            IconName::Star
                                        })
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.toggle_appimage_pin(&item_pin, cx);
                                        })),
                                ),
                        )
                        // Primary actions
                        .child(
                            h_flex()
                                .gap(px(6.0))
                                .child(
                                    Button::new("ai-ins-launch")
                                        .small()
                                        .primary()
                                        .icon(IconName::Play)
                                        .label("Launch")
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.launch_appimage(&item_launch, cx);
                                        })),
                                )
                                .when(item.status == AppImageStatus::InboxUnorganized, |el| {
                                    el.child(
                                        Button::new("ai-ins-integrate")
                                            .small()
                                            .outline()
                                            .icon(IconName::Plus)
                                            .label("Integrate")
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.integrate_appimage(item_integrate.clone(), cx);
                                            })),
                                    )
                                })
                                .child(
                                    Button::new("ai-ins-delete")
                                        .small()
                                        .outline()
                                        .icon(IconName::Delete)
                                        .label("Uninstall")
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.uninstall_appimage(item_uninstall.clone(), cx);
                                        })),
                                ),
                        )
                        // Metadata rows
                        .child(
                            v_flex()
                                .w_full()
                                .child(meta_row("Status", item.status.label(), false, &shell.resolved_mono_font, p))
                                .child(meta_row("Size", format_bytes(item.size_bytes), true, &shell.resolved_mono_font, p))
                                .child(meta_row("Format", format!("{} · {}", item.kind.label(), item.arch), true, &shell.resolved_mono_font, p))
                                .child(meta_row(
                                    "Version",
                                    item.version.clone().unwrap_or_else(|| "Unspecified".into()),
                                    true,
                                    &shell.resolved_mono_font,
                                    p,
                                ))
                                .child(meta_row(
                                    "Update Info",
                                    item.effective_update_info()
                                        .map(|u| u.display_summary())
                                        .unwrap_or_else(|| "Not configured".into()),
                                    false,
                                    &shell.resolved_mono_font,
                                    p,
                                )),
                        )
                        // Delta Update (zsync) Box
                        .child(
                            div()
                                .w_full()
                                .p(px(10.0))
                                .rounded(px(8.0))
                                .bg(p.surface_elevated)
                                .border_1()
                                .border_color(p.border_subtle)
                                .child(
                                    v_flex()
                                        .gap(px(8.0))
                                        .child(
                                            h_flex()
                                                .justify_between()
                                                .items_center()
                                                .child(
                                                    div()
                                                        .text_xs()
                                                        .font_weight(FontWeight::SEMIBOLD)
                                                        .text_color(p.text_primary)
                                                        .child("Binary Delta Updates (zsync)"),
                                                )
                                                .child(pill(
                                                    if item.supports_zsync() {
                                                        "Delta Ready"
                                                    } else {
                                                        "Manual URL"
                                                    },
                                                    if item.supports_zsync() {
                                                        p.accent_soft
                                                    } else {
                                                        p.surface_active
                                                    },
                                                    if item.supports_zsync() {
                                                        p.accent
                                                    } else {
                                                        p.text_muted
                                                    },
                                                )),
                                        )
                                        .child(
                                            div()
                                                .text_xs()
                                                .text_color(p.text_muted)
                                                .child("Only changed blocks are downloaded via HTTP Range requests and verified with SHA-1."),
                                        )
                                        .when_some(avail.clone(), |el, av| {
                                            let badge_bg = if av.up_to_date {
                                                p.success_soft
                                            } else if av.method == UpdateMethod::ZsyncDelta {
                                                p.accent_soft
                                            } else {
                                                p.warning_soft
                                            };
                                            let badge_fg = if av.up_to_date {
                                                p.success
                                            } else if av.method == UpdateMethod::ZsyncDelta {
                                                p.accent
                                            } else {
                                                p.warning
                                            };
                                            el.child(
                                                v_flex()
                                                    .gap(px(4.0))
                                                    .p(px(8.0))
                                                    .rounded(px(6.0))
                                                    .bg(badge_bg)
                                                    .child(
                                                        div()
                                                            .text_xs()
                                                            .font_weight(FontWeight::MEDIUM)
                                                            .text_color(badge_fg)
                                                            .child(av.summary.clone()),
                                                    ),
                                            )
                                        })
                                        .when_some(item.overrides.last_delta_saved_bytes, |el, saved| {
                                            el.child(
                                                div()
                                                    .text_xs()
                                                    .text_color(p.success)
                                                    .child(format!(
                                                        "Last update saved {} via zsync delta.",
                                                        format_bytes(saved)
                                                    )),
                                            )
                                        })
                                        .child(
                                            h_flex()
                                                .gap(px(6.0))
                                                .child(
                                                    Button::new("ai-check-delta")
                                                        .xsmall()
                                                        .outline()
                                                        .icon(IconName::RotateCw)
                                                        .label("Check Update")
                                                        .on_click(cx.listener(move |this, _, _, cx| {
                                                            this.check_single_appimage_update(
                                                                item_check.clone(),
                                                                cx,
                                                            );
                                                        })),
                                                )
                                                .when_some(
                                                    avail.filter(|a| !a.up_to_date),
                                                    |el, av| {
                                                        el.child(
                                                            Button::new("ai-apply-delta")
                                                                .xsmall()
                                                                .primary()
                                                                .label("Apply Delta")
                                                                .on_click(cx.listener(
                                                                    move |this, _, _, cx| {
                                                                        this.apply_appimage_update(
                                                                            item_apply.clone(),
                                                                            av.clone(),
                                                                            cx,
                                                                        );
                                                                    },
                                                                )),
                                                        )
                                                    },
                                                )
                                                .when(has_backup, |el| {
                                                    el.child(
                                                        Button::new("ai-rollback")
                                                            .xsmall()
                                                            .outline()
                                                            .icon(IconName::Undo)
                                                            .label("Rollback")
                                                            .on_click(cx.listener(
                                                                move |this, _, _, cx| {
                                                                    this.rollback_appimage(
                                                                        item_rollback.clone(),
                                                                        cx,
                                                                    );
                                                                },
                                                            )),
                                                    )
                                                }),
                                        ),
                                ),
                        )
                        // Launch overrides & update source editor
                        .child(
                            v_flex()
                                .gap(px(8.0))
                                .child(
                                    div()
                                        .text_xs()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(p.text_muted)
                                        .child("LAUNCH & UPDATE OVERRIDES"),
                                )
                                .child(
                                    v_flex()
                                        .gap(px(4.0))
                                        .child(div().text_xs().text_color(p.text_secondary).child("Update Source (GitHub URL or .zsync)"))
                                        .child(Input::new(&shell.ai_update_url_input).small()),
                                )
                                .child(
                                    v_flex()
                                        .gap(px(4.0))
                                        .child(div().text_xs().text_color(p.text_secondary).child("Extra CLI Flags"))
                                        .child(Input::new(&shell.ai_args_input).small()),
                                )
                                .child(
                                    v_flex()
                                        .gap(px(4.0))
                                        .child(div().text_xs().text_color(p.text_secondary).child("Environment (KEY=VAL, space-separated)"))
                                        .child(Input::new(&shell.ai_env_input).small()),
                                )
                                .child(
                                    h_flex()
                                        .justify_between()
                                        .items_center()
                                        .child(
                                            div()
                                                .text_xs()
                                                .text_color(p.text_secondary)
                                                .child("--appimage-extract-and-run (No FUSE)"),
                                        )
                                        .child(
                                            Switch::new("ai-extract-switch")
                                                .checked(item.overrides.extract_and_run)
                                                .on_click(cx.listener(move |this, checked, _, cx| {
                                                    this.set_appimage_extract_and_run(
                                                        &item_extract,
                                                        *checked,
                                                        cx,
                                                    );
                                                })),
                                        ),
                                )
                                .child(
                                    v_flex()
                                        .gap(px(4.0))
                                        .child(div().text_xs().text_color(p.text_secondary).child("Sandbox"))
                                        .child(h_flex().gap(px(6.0)).children(
                                            SandboxMode::ALL.into_iter().map(|mode| {
                                                let it = item.clone();
                                                filter_chip(
                                                    SharedString::from(format!("sb-{}", mode.label())),
                                                    mode.label(),
                                                    item.overrides.sandbox == mode,
                                                    p,
                                                )
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    this.set_appimage_sandbox(&it, mode, cx);
                                                }))
                                            }),
                                        )),
                                )
                                .child(
                                    Button::new("ai-save-overrides")
                                        .small()
                                        .outline()
                                        .icon(IconName::Check)
                                        .label("Save & Update .desktop")
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.save_appimage_inspector_inputs(item_save.clone(), cx);
                                        })),
                                ),
                        ),
                ),
            )
        })
}
