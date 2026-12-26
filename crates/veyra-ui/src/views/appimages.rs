use crate::shell::VeyraShell;
use crate::state::{AppImageFilter, ConfirmAction, ConfirmDialog};
use crate::widgets::{
    BtnTone, app_icon_view, empty_state, keycap, meta_row, section_heading, segment_item,
    segmented_track, status_dot, tag, veyra_btn, veyra_btn_sm, veyra_icon_btn, veyra_input,
    veyra_toggle,
};
use gpui_kit::component::scroll::Scrollbar;
use gpui_kit::component::{Icon, IconName, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use veyra_appimage::{AppImageStatus, SandboxMode, UpdateMethod};
use veyra_core::format_bytes;
use veyra_theme::{DIALOG_OPEN, VeyraPalette, ease_out};

pub fn render_appimages(
    shell: &VeyraShell,
    window: &Window,
    cx: &mut Context<VeyraShell>,
) -> impl IntoElement {
    let p = &shell.palette;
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
    let migrate_count = shell.organize_plan.migrate_items.len();
    let show_banner = migrate_count > 0
        || (dup_count > 0 && shell.appimage_filter != AppImageFilter::Managed);

    let (list_width, inset) = crate::widgets::split_widths(window);
    h_flex()
        .size_full()
        .overflow_hidden()
        // LEFT MASTER LIST PANE
        .child(
            v_flex()
                .w(px(list_width))
                .h_full()
                .flex_shrink_0()
                .overflow_hidden()
                .bg(p.bg_secondary)
                .border_r_1()
                .border_color(p.hairline)
                // Clean stacked header (Row 1: Search + Rescan, Row 2: Segmented filters)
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
                                        "ai-search-box",
                                        &shell.appimage_search,
                                        Some(IconName::Search),
                                        window,
                                        cx,
                                        p,
                                    )),
                                )
                                .child(
                                    veyra_btn_sm(
                                        "ai-organize-btn",
                                        "Organize",
                                        None,
                                        BtnTone::Subtle,
                                        p,
                                    )
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.open_organize_modal(cx);
                                    })),
                                )
                                .child(
                                    veyra_icon_btn("ai-rescan", IconName::RefreshCw, "Rescan AppImages", false, p)
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.rescan_appimages(cx);
                                        })),
                                ),
                        )
                        .child(
                            segmented_track(p).w_full().children(AppImageFilter::ALL.into_iter().map(|f| {
                                let count = match f {
                                    AppImageFilter::All => shell.appimage_report.items.len(),
                                    AppImageFilter::Managed => shell.appimage_report.managed_count,
                                    AppImageFilter::Inbox => shell.appimage_report.inbox_count,
                                    AppImageFilter::Duplicates => dup_count,
                                };
                                segment_item(
                                    SharedString::from(format!("ai-seg-{}", f.label())),
                                    if list_width < 340. { f.label().to_string() } else { format!("{} {}", f.label(), count) },
                                    shell.appimage_filter == f,
                                    p,
                                )
                                .px(px(4.))
                                .flex_grow(1.)
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.appimage_filter = f;
                                    cx.notify();
                                }))
                            })),
                        ),
                )
                // Unified calm inline banner for AppManager migration and/or duplicate cleanup
                .when(show_banner, |el| {
                    let banner_bg = if migrate_count > 0 {
                        p.accent_wash
                    } else {
                        p.warning_wash
                    };
                    let dot_col = if migrate_count > 0 {
                        p.accent
                    } else {
                        p.warning
                    };
                    let summary_text = if migrate_count > 0 && dup_count > 0 {
                        format!("{migrate_count} from AppManager · {dup_count} duplicates")
                    } else if migrate_count > 0 {
                        format!("{migrate_count} apps ready to migrate")
                    } else {
                        format!("{dup_count} duplicates · {}", format_bytes(dup_reclaim))
                    };
                    el.child(
                        h_flex()
                            .w_full()
                            .px(px(12.0))
                            .py(px(8.0))
                            .gap(px(8.0))
                            .bg(banner_bg)
                            .border_b_1()
                            .border_color(p.hairline)
                            .justify_between()
                            .items_center()
                            .flex_shrink_0()
                            .child(
                                h_flex()
                                    .flex_1()
                                    .min_w_0()
                                    .gap(px(7.0))
                                    .items_center()
                                    .child(status_dot(dot_col))
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(p.text_primary)
                                            .truncate()
                                            .child(summary_text),
                                    ),
                            )
                            .child(if migrate_count > 0 {
                                veyra_btn_sm(
                                    "ai-banner-organize",
                                    "Review",
                                    None,
                                    BtnTone::Subtle,
                                    p,
                                )
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.open_organize_modal(cx);
                                }))
                                .into_any_element()
                            } else {
                                veyra_btn_sm(
                                    "ai-clean-dups",
                                    "Clean old",
                                    None,
                                    BtnTone::Subtle,
                                    p,
                                )
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.request_confirm(
                                        ConfirmDialog {
                                            title: "Clean duplicate AppImage copies?".into(),
                                            message: format!(
                                                "Older copies across {dup_count} duplicate group(s) will be removed while keeping the newest managed build."
                                            ),
                                            detail: Some(format!(
                                                "Reclaims {} of disk space",
                                                format_bytes(dup_reclaim)
                                            )),
                                            confirm_label: "Clean old copies".into(),
                                            action: ConfirmAction::CleanDuplicateAppImages,
                                        },
                                        cx,
                                    );
                                }))
                                .into_any_element()
                            }),
                    )
                })
                // Scrollable hairline AppImage rows
                .child(
                    div()
                        .id("ai-list-scroll")
                        .flex_1()
                        .w_full()
                        .overflow_y_scroll()
                        .p(px(8.0))
                        .child(if filtered.is_empty() {
                            empty_state(
                                "No AppImages here",
                                "Drop .AppImage files into ~/Applications or ~/Downloads and press Rescan.",
                                p,
                            )
                        } else {
                            let mut list = v_flex().w_full().gap(px(2.0));
                            for item in &filtered {
                                let is_sel = selected.as_ref().is_some_and(|s| s.id == item.id);
                                let item_id = item.id.clone();
                                let item_launch = item.clone();
                                let item_integrate = item.clone();
                                let update_avail = shell.appimage_updates.get(&item.id);
                                let is_inbox = item.status == AppImageStatus::InboxUnorganized;

                                let dot_color = match item.status {
                                    AppImageStatus::Managed => p.accent,
                                    AppImageStatus::IntegratedExternal => p.info,
                                    AppImageStatus::InboxUnorganized => p.warning,
                                };

                                list = list.child(
                                    div()
                                        .id(SharedString::from(format!("ai-row-{}", item.id)))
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
                                                        .gap(px(10.0))
                                                        .items_center()
                                                        .flex_1()
                                                        .min_w_0()
                                                        .child(app_icon_view(
                                                            item.resolved_icon.as_deref(),
                                                            &item.display_name,
                                                        28.0,
                                                            p,
                                                        ))
                                                        .child(
                                                            v_flex()
                                                                .flex_1()
                                                                .min_w_0()
                                                                .gap(px(1.5))
                                                                .child(
                                                                    h_flex()
                                                                        .w_full()
                                                                        .min_w_0()
                                                                        .gap(px(6.0))
                                                                        .items_center()
                                                                        .child(
                                                                            div()
                                                                                .flex_1()
                                                                                .min_w_0()
                                                                                .text_sm()
                                                                                .font_weight(FontWeight::MEDIUM)
                                                                                .text_color(p.text_primary)
                                                                                .truncate()
                                                                                .child(item.display_name.clone()),
                                                                        )
                                                                        .when(item.supports_zsync(), |el| {
                                                                            el.child(tag("zsync", p.accent_wash, p.accent))
                                                                        })
                                                                        .when_some(update_avail, |el, av| {
                                                                            if !av.up_to_date {
                                                                                el.child(tag(
                                                                                    av.latest_version.clone().unwrap_or_else(|| "Update".into()),
                                                                                    p.success_wash,
                                                                                    p.success,
                                                                                ))
                                                                            } else {
                                                                                el
                                                                            }
                                                                        }),
                                                                )
                                                                .child(
                                                                    h_flex()
                                                                        .gap(px(6.0))
                                                                        .items_center()
                                                                        .child(status_dot(dot_color))
                                                                        .child(
                                                                            div()
                                                                                .text_xs()
                                                                                .font_family(mono.clone())
                                                                                .text_color(p.text_muted)
                                                                                .truncate()
                                                                                .child(format!(
                                                                                    "{}{}",
                                                                                    item.version
                                                                                        .as_deref()
                                                                                        .map(|v| format!("v{v} · "))
                                                                                        .unwrap_or_default(),
                                                                                    format_bytes(item.size_bytes),
                                                                                )),
                                                                        ),
                                                                ),
                                                        ),
                                                )
                                                .child(
                                                    h_flex()
                                                        .gap(px(6.0))
                                                        .items_center()
                                                        .flex_shrink_0()
                                                        .when(is_inbox, |el| {
                                                            let it = item_integrate.clone();
                                                            el.child(
                                                                veyra_btn_sm(
                                                                    SharedString::from(format!("ai-int-{}", item.id)),
                                                                    "Integrate",
                                                                    None,
                                                                    BtnTone::Accent,
                                                                    p,
                                                                )
                                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                                    this.integrate_appimage(it.clone(), cx);
                                                                })),
                                                            )
                                                        })
                                                        .child(
                                                            veyra_icon_btn(
                                                                SharedString::from(format!("ai-run-{}", item.id)),
                                                                IconName::Play,
                                                                "Launch AppImage",
                                                                false,
                                                                p,
                                                            )
                                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                                this.launch_appimage(&item_launch, cx);
                                                            })),
                                                        ),
                                                ),
                                        ),
                                );
                            }
                            list
                        }),
                ),
        )
        // RIGHT OPEN CENTERED DETAIL CANVAS
        .child(
            div()
                .id("ai-inspector-scroll")
                .flex_1()
                .min_w_0()
                .h_full()
                .bg(p.bg_canvas)
                .overflow_y_scroll()
                .px(px(inset))
                .py(px(28.0))
                .child(
                    div()
                        .w_full()
                        .flex()
                        .child(if let Some(item) = selected {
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
                    let item_dir = item.path.parent().map(|d| d.to_path_buf());
                    let has_backup = item
                        .overrides
                        .rollback_backup
                        .as_ref()
                        .is_some_and(|b| b.exists());

                    v_flex()
                        .w_full()
                        .max_w(px(680.0))
                        .gap(px(24.0))
                        // Header + Actions
                        .child(
                            v_flex()
                                .gap(px(12.0))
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
                                                    item.resolved_icon.as_deref(),
                                                    &item.display_name,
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
                                                ),
                                        )
                                        .child(
                                            veyra_icon_btn(
                                                "ai-ins-pin",
                                                if item.overrides.pinned {
                                                    IconName::StarFill
                                                } else {
                                                    IconName::Star
                                                },
                                                if item.overrides.pinned { "Unpin AppImage" } else { "Pin AppImage" },
                                                item.overrides.pinned,
                                                p,
                                            )
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.toggle_appimage_pin(&item_pin, cx);
                                            })),
                                        ),
                                )
                                .child(
                                    h_flex()
                                        .gap(px(6.0))
                                        .flex_wrap()
                                        .child(
                                            veyra_btn(
                                                "ai-ins-launch",
                                                "Launch",
                                                Some(IconName::Play),
                                                BtnTone::Accent,
                                                p,
                                            )
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.launch_appimage(&item_launch, cx);
                                            })),
                                        )
                                        .when(item.status == AppImageStatus::InboxUnorganized, |el| {
                                            el.child(
                                                veyra_btn(
                                                    "ai-ins-int",
                                                    "Integrate",
                                                    Some(IconName::Plus),
                                                    BtnTone::Subtle,
                                                    p,
                                                )
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    this.integrate_appimage(item_integrate.clone(), cx);
                                                })),
                                            )
                                        })
                                        .when_some(item_dir, |el, dir| {
                                            el.child(
                                                veyra_btn(
                                                    "ai-ins-folder",
                                                        "Open folder",
                                                        Some(IconName::FolderOpen),
                                                    BtnTone::Subtle,
                                                    p,
                                                )
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    this.open_folder(&dir, cx);
                                                })),
                                            )
                                        })
                                        .child(
                                            veyra_btn(
                                                "ai-ins-del",
                                                "Uninstall",
                                                None,
                                                BtnTone::Danger,
                                                p,
                                            )
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.request_confirm(
                                                    ConfirmDialog {
                                                        title: format!(
                                                            "Uninstall {}?",
                                                            item_uninstall.display_name
                                                        ),
                                                        message: "This removes the AppImage binary, its desktop launcher entry, and any stored rollback backup.".into(),
                                                        detail: Some(format!(
                                                            "{} ({})",
                                                            item_uninstall.path.display(),
                                                            format_bytes(item_uninstall.size_bytes)
                                                        )),
                                                        confirm_label: "Uninstall".into(),
                                                        action: ConfirmAction::UninstallAppImage(
                                                            Box::new(item_uninstall.clone()),
                                                        ),
                                                    },
                                                    cx,
                                                );
                                            })),
                                        ),
                                ),
                        )
                        // Metadata list
                        .child(
                            v_flex()
                                .w_full()
                                .child(section_heading("Details", p))
                                .child(meta_row("Status", item.status.label(), false, &shell.resolved_mono_font, p))
                                .child(meta_row("Location", item.path.to_string_lossy().to_string(), true, &shell.resolved_mono_font, p))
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
                                    "Update source",
                                    item.effective_update_info()
                                        .map(|u| u.display_summary())
                                        .unwrap_or_else(|| "Not configured".into()),
                                    false,
                                    &shell.resolved_mono_font,
                                    p,
                                )),
                        )
                        // Binary Delta Updates (zsync)
                        .child(
                            v_flex()
                                .w_full()
                                .gap(px(10.0))
                                .pb(px(18.0))
                                .border_b_1()
                                .border_color(p.hairline)
                                .child(
                                    h_flex()
                                        .justify_between()
                                        .items_center()
                                        .flex_wrap()
                                        .child(section_heading("Updates", p))
                                        .child(tag(
                                            if item.supports_zsync() {
                                                "zsync"
                                            } else {
                                                "Manual URL"
                                            },
                                            if item.supports_zsync() {
                                                p.accent_wash
                                            } else {
                                                p.bg_control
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
                                        .child(if item.supports_zsync() {
                                            "Only changed blocks are downloaded. The file is verified before replacement."
                                        } else {
                                            "Set an update URL below to check for new versions."
                                        }),
                                )
                                .when_some(avail.clone(), |el, av| {
                                    let (bg, fg) = if av.up_to_date {
                                        (p.success_wash, p.success)
                                    } else if av.method == UpdateMethod::ZsyncDelta {
                                        (p.accent_wash, p.accent)
                                    } else {
                                        (p.warning_wash, p.warning)
                                    };
                                    el.child(
                                        div()
                                            .px(px(10.0))
                                            .py(px(7.0))
                                            .rounded(px(6.0))
                                            .bg(bg)
                                            .text_xs()
                                            .text_color(fg)
                                            .child(av.summary),
                                    )
                                })
                                .when_some(item.overrides.last_delta_saved_bytes, |el, saved| {
                                    el.child(
                                        div()
                                            .text_xs()
                                            .text_color(p.accent)
                                            .child(format!(
                                                "Last delta update saved {} of bandwidth.",
                                                format_bytes(saved)
                                            )),
                                    )
                                })
                                .child(
                                    h_flex()
                                        .gap(px(6.0))
                                        .flex_wrap()
                                        .child(
                                            veyra_btn(
                                                "ai-chk-delta",
                                                "Check for updates",
                                                Some(IconName::RotateCw),
                                                BtnTone::Subtle,
                                                p,
                                            )
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.check_single_appimage_update(item_check.clone(), cx);
                                            })),
                                        )
                                        .when_some(avail.filter(|a| !a.up_to_date), |el, av| {
                                            el.child(
                                                veyra_btn(
                                                    "ai-apply-delta",
                                                    "Apply delta",
                                                    None,
                                                    BtnTone::Accent,
                                                    p,
                                                )
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    this.apply_appimage_update(
                                                        item_apply.clone(),
                                                        av.clone(),
                                                        cx,
                                                    );
                                                })),
                                            )
                                        })
                                        .when(has_backup, |el| {
                                            el.child(
                                                veyra_btn(
                                                    "ai-rollback",
                                                    "Rollback",
                                                    Some(IconName::Undo),
                                                    BtnTone::Subtle,
                                                    p,
                                                )
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    this.rollback_appimage(item_rollback.clone(), cx);
                                                })),
                                            )
                                        }),
                                ),
                        )
                        // Launcher configuration
                        .child(
                            v_flex()
                                .w_full()
                                .gap(px(12.0))
                                .child(section_heading("Launch configuration", p))
                                .child(
                                    v_flex()
                                        .gap(px(4.0))
                                        .child(div().text_xs().text_color(p.text_secondary).child("Update URL (GitHub repo or .zsync)"))
                                        .child(veyra_input(
                                            "ai-inp-url",
                                            &shell.ai_update_url_input,
                                            None,
                                            window,
                                            cx,
                                            p,
                                        )),
                                )
                                .child(
                                    v_flex()
                                        .gap(px(4.0))
                                        .child(div().text_xs().text_color(p.text_secondary).child("CLI arguments"))
                                        .child(veyra_input(
                                            "ai-inp-args",
                                            &shell.ai_args_input,
                                            None,
                                            window,
                                            cx,
                                            p,
                                        )),
                                )
                                .child(
                                    v_flex()
                                        .gap(px(4.0))
                                        .child(div().text_xs().text_color(p.text_secondary).child("Environment variables"))
                                        .child(veyra_input(
                                            "ai-inp-env",
                                            &shell.ai_env_input,
                                            None,
                                            window,
                                            cx,
                                            p,
                                        )),
                                )
                                .child(
                                    h_flex()
                                        .w_full()
                                        .py(px(6.0))
                                        .justify_between()
                                        .items_center()
                                        .child(
                                            v_flex()
                                                .child(div().text_xs().text_color(p.text_primary).child("Run without FUSE"))
                                                .child(div().text_xs().text_color(p.text_muted).child("--appimage-extract-and-run")),
                                        )
                                        .child(
                                            veyra_toggle("ai-extract-tog", item.overrides.extract_and_run, p)
                                                .aria_label("Run without FUSE")
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    this.set_appimage_extract_and_run(
                                                        &item_extract,
                                                        !item_extract.overrides.extract_and_run,
                                                        cx,
                                                    );
                                                })),
                                        ),
                                )
                                .child(
                                    v_flex()
                                        .gap(px(6.0))
                                        .child(div().text_xs().text_color(p.text_secondary).child("Sandbox"))
                                        .child(h_flex().child(segmented_track(p).children(
                                            SandboxMode::ALL.into_iter().map(|mode| {
                                                let it = item.clone();
                                                let lbl = match mode {
                                                    SandboxMode::None => "Off",
                                                    SandboxMode::Bubblewrap => "Bubblewrap",
                                                    SandboxMode::Firejail => "Firejail",
                                                };
                                                segment_item(
                                                    SharedString::from(format!("sb-{lbl}")),
                                                    lbl,
                                                    item.overrides.sandbox == mode,
                                                    p,
                                                )
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    this.set_appimage_sandbox(&it, mode, cx);
                                                }))
                                            }),
                                        ))),
                                )
                                .child(
                                    h_flex().pt(px(4.0)).child(
                                        veyra_btn(
                                            "ai-save-ov",
                                            "Save & update launcher",
                                            Some(IconName::Check),
                                            BtnTone::Subtle,
                                            p,
                                        )
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.save_appimage_inspector_inputs(item_save.clone(), cx);
                                        })),
                                    ),
                                ),
                        )
                        .into_any_element()
                } else {
                    empty_state(
                        "No AppImage selected",
                        "Choose an AppImage on the left to inspect its metadata, delta updates, and launch flags.",
                        p,
                    )
                    .into_any_element()
                }),
                ),
        )
}

fn org_checkbox(checked: bool, p: &VeyraPalette) -> Div {
    div()
        .size(px(16.0))
        .rounded(px(4.0))
        .bg(if checked { p.accent } else { p.bg_input })
        .border_1()
        .border_color(if checked {
            p.accent
        } else {
            p.border_control_hover
        })
        .flex()
        .items_center()
        .justify_center()
        .flex_shrink_0()
        .when(checked, |el| {
            el.child(Icon::new(IconName::Check).size(px(11.0)).text_color(p.accent_fg))
        })
}

pub fn render_organize_modal(shell: &VeyraShell, cx: &mut Context<VeyraShell>) -> impl IntoElement {
    let p = &shell.palette;
    let mono = SharedString::from(shell.resolved_mono_font.clone());
    let plan = &shell.organize_plan;
    let sel = &shell.organize_selection;

    let mig_total = plan.migrate_items.len();
    let mig_selected = sel.migrate_ids.len();
    let all_mig_on = mig_total > 0 && mig_selected == mig_total;

    let inbox_total = plan.inbox_items.len();
    let inbox_selected = sel.inbox_ids.len();
    let all_inbox_on = inbox_total > 0 && inbox_selected == inbox_total;

    let dup_count = plan.duplicate_files.len();
    let dup_bytes = plan.duplicate_reclaimable_bytes;
    let total_actions = sel.action_count(plan);
    let running = shell.organize_running;

    let mut summary_parts = Vec::new();
    if mig_selected > 0 {
        summary_parts.push(format!("{mig_selected} to migrate"));
    }
    if inbox_selected > 0 {
        summary_parts.push(format!("{inbox_selected} to move"));
    }
    if sel.clean_duplicates && dup_count > 0 {
        summary_parts.push(format!(
            "{dup_count} old copies ({})",
            format_bytes(dup_bytes)
        ));
    }
    let footer_summary = if summary_parts.is_empty() {
        "Select at least one action above".to_string()
    } else {
        summary_parts.join(" · ")
    };

    let mut body = v_flex().w_full().gap(px(20.0));

    // Bucket 1: Migrate external AppManager / Gear Lever launchers (reversible backup!)
    if mig_total > 0 {
        let mut mig_list = v_flex()
            .w_full()
            .rounded(px(8.0))
            .bg(p.bg_secondary)
            .border_1()
            .border_color(p.hairline)
            .overflow_hidden();

        for (idx, cand) in plan.migrate_items.iter().enumerate() {
            let id = cand.item.id.clone();
            let checked = sel.migrate_ids.contains(&id);
            let badges = cand.summary_badges();
            mig_list = mig_list.child(
                h_flex()
                    .id(SharedString::from(format!("org-mig-{idx}")))
                    .w_full()
                    .px(px(12.0))
                    .py(px(6.5))
                    .when(idx + 1 < mig_total, |r| {
                        r.border_b_1().border_color(p.hairline)
                    })
                    .hover(|s| s.bg(p.bg_hover))
                    .cursor_pointer()
                    .justify_between()
                    .items_center()
                    .gap(px(10.0))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.toggle_organize_migrate_item(id.clone(), cx);
                    }))
                    .child(
                        h_flex()
                            .flex_1()
                            .min_w_0()
                            .gap(px(10.0))
                            .items_center()
                            .child(org_checkbox(checked, p))
                            .child(app_icon_view(
                                cand.item.resolved_icon.as_deref(),
                                &cand.item.display_name,
                                22.0,
                                p,
                            ))
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(p.text_primary)
                                    .truncate()
                                    .child(cand.item.display_name.clone()),
                            )
                            .when_some(cand.item.version.clone(), |r, v| {
                                r.child(
                                    div()
                                        .text_xs()
                                        .font_family(mono.clone())
                                        .text_color(p.text_muted)
                                        .child(format!("v{v}")),
                                )
                            }),
                    )
                    .child(
                        h_flex()
                            .gap(px(5.0))
                            .items_center()
                            .flex_shrink_0()
                            .children(badges.into_iter().take(2).map(|b| {
                                tag(b, p.accent_wash, p.accent)
                            }))
                            .child(tag(
                                cand.source_manager.clone(),
                                p.bg_control,
                                p.text_muted,
                            )),
                    ),
            );
        }

        body = body.child(
            v_flex()
                .w_full()
                .gap(px(8.0))
                .child(
                    h_flex()
                        .w_full()
                        .justify_between()
                        .items_center()
                        .gap(px(10.0))
                        .child(
                            h_flex()
                                .gap(px(7.0))
                                .items_center()
                                .child(
                                    div()
                                        .text_sm()
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(p.text_primary)
                                        .child("Migrate installed launchers"),
                                )
                                .child(tag(
                                    format!("{mig_selected}/{mig_total}"),
                                    p.accent_wash,
                                    p.accent,
                                ))
                                .child(tag("Auto backup", p.success_wash, p.success)),
                        )
                        .child(
                            veyra_toggle("org-mig-all", all_mig_on, p)
                                .aria_label("Toggle all AppManager migrations")
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.toggle_organize_migrate_all(cx);
                                })),
                        ),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(p.text_muted)
                        .child("Hands over shortcuts, launch flags, and update URLs to Veyra in place. App files and personal data stay untouched."),
                )
                .child(mig_list),
        );
    }

    // Bucket 2: Selectable genuinely new Inbox AppImages to move & integrate into ~/Applications
    if inbox_total > 0 {
        let mut inbox_list = v_flex()
            .w_full()
            .rounded(px(8.0))
            .bg(p.bg_secondary)
            .border_1()
            .border_color(p.hairline)
            .overflow_hidden();

        for (idx, cand) in plan.inbox_items.iter().enumerate() {
            let id = cand.item.id.clone();
            let checked = sel.inbox_ids.contains(&id);
            inbox_list = inbox_list.child(
                h_flex()
                    .id(SharedString::from(format!("org-inb-{idx}")))
                    .w_full()
                    .px(px(12.0))
                    .py(px(8.0))
                    .when(idx + 1 < inbox_total, |r| {
                        r.border_b_1().border_color(p.hairline)
                    })
                    .hover(|s| s.bg(p.bg_hover))
                    .cursor_pointer()
                    .justify_between()
                    .items_center()
                    .gap(px(10.0))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.toggle_organize_inbox_item(id.clone(), cx);
                    }))
                    .child(
                        h_flex()
                            .flex_1()
                            .min_w_0()
                            .gap(px(10.0))
                            .items_center()
                            .child(org_checkbox(checked, p))
                            .child(app_icon_view(
                                cand.item.resolved_icon.as_deref(),
                                &cand.item.display_name,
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
                                            .child(cand.item.display_name.clone()),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .font_family(mono.clone())
                                            .text_color(p.text_muted)
                                            .truncate()
                                            .child(format!(
                                                "{} · {}",
                                                cand.source_dir_label,
                                                format_bytes(cand.item.size_bytes)
                                            )),
                                    ),
                            ),
                    )
                    .child(tag("Move & integrate", p.bg_control, p.text_muted)),
            );
        }

        body = body.child(
            v_flex()
                .w_full()
                .gap(px(8.0))
                .child(
                    h_flex()
                        .w_full()
                        .justify_between()
                        .items_center()
                        .gap(px(10.0))
                        .child(
                            h_flex()
                                .gap(px(7.0))
                                .items_center()
                                .child(
                                    div()
                                        .text_sm()
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(p.text_primary)
                                        .child(format!(
                                            "Move new apps to {}",
                                            shell.config.appimages.managed_dir
                                        )),
                                )
                                .child(tag(
                                    format!("{inbox_selected}/{inbox_total}"),
                                    p.bg_control,
                                    p.text_secondary,
                                )),
                        )
                        .child(
                            veyra_btn_sm(
                                "org-inb-all",
                                if all_inbox_on { "Clear all" } else { "Select all" },
                                None,
                                BtnTone::Ghost,
                                p,
                            )
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.toggle_organize_inbox_all(cx);
                            })),
                        ),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(p.text_muted)
                        .child("Pick which unorganized downloads to move into your Veyra library and add to your app menu."),
                )
                .child(inbox_list),
        );
    }

    // Bucket 3: Optional cleanup of older duplicate copies
    if dup_count > 0 {
        let mut dup_tags = h_flex().w_full().gap(px(5.0)).flex_wrap();
        for d in plan.duplicate_files.iter().take(6) {
            dup_tags = dup_tags.child(tag(d.file_name.clone(), p.bg_control, p.text_muted));
        }
        if dup_count > 6 {
            dup_tags = dup_tags.child(tag(
                format!("+{} more", dup_count - 6),
                p.bg_control,
                p.text_muted,
            ));
        }

        body = body.child(
            v_flex()
                .w_full()
                .p(px(12.0))
                .rounded(px(8.0))
                .bg(p.bg_secondary)
                .border_1()
                .border_color(if sel.clean_duplicates {
                    p.warning
                } else {
                    p.hairline
                })
                .gap(px(8.0))
                .child(
                    h_flex()
                        .w_full()
                        .justify_between()
                        .items_center()
                        .gap(px(10.0))
                        .child(
                            h_flex()
                                .gap(px(7.0))
                                .items_center()
                                .child(status_dot(p.warning))
                                .child(
                                    div()
                                        .text_sm()
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(p.text_primary)
                                        .child("Clean older duplicate copies"),
                                )
                                .child(tag(
                                    format!("{dup_count} files · {}", format_bytes(dup_bytes)),
                                    p.warning_wash,
                                    p.warning,
                                )),
                        )
                        .child(
                            veyra_toggle("org-clean-dups", sel.clean_duplicates, p)
                                .aria_label("Clean older duplicate copies")
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.toggle_organize_clean_dups(cx);
                                })),
                        ),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(p.text_muted)
                        .child("Removes superseded versions while keeping your newest managed copy safe."),
                )
                .child(dup_tags),
        );
    }

    // All tidy empty state
    if plan.is_empty() {
        body = body.child(
            v_flex()
                .w_full()
                .py(px(24.0))
                .items_center()
                .gap(px(8.0))
                .child(
                    div()
                        .size(px(36.0))
                        .rounded(px(10.0))
                        .bg(p.success_wash)
                        .border_1()
                        .border_color(p.success)
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(Icon::new(IconName::Check).size(px(18.0)).text_color(p.success)),
                )
                .child(
                    div()
                        .text_sm()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(p.text_primary)
                        .child("Your AppImage library is completely organized"),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(p.text_muted)
                        .child(if plan.appmanager_present {
                            "All installed apps are managed by Veyra. You can safely uninstall AppManager anytime."
                        } else {
                            "No external launchers, unorganized downloads, or duplicate copies were found."
                        }),
                ),
        );
    }

    // Optional Reversible Backup Restore bar
    if let Some(bak) = &shell.latest_migration_backup {
        let count = bak.launcher_count;
        let created = bak.created_at.clone();
        body = body.child(
            h_flex()
                .w_full()
                .px(px(12.0))
                .py(px(10.0))
                .rounded(px(8.0))
                .bg(p.bg_input)
                .border_1()
                .border_color(p.hairline)
                .justify_between()
                .items_center()
                .gap(px(12.0))
                .child(
                    v_flex()
                        .flex_1()
                        .min_w_0()
                        .gap(px(2.0))
                        .child(
                            div()
                                .text_xs()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(p.text_primary)
                                .child("Migration backup available"),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(p.text_muted)
                                .truncate()
                                .child(format!("{count} original shortcut(s) saved on {created}")),
                        ),
                )
                .child(
                    veyra_btn_sm(
                        "org-restore-bak",
                        "Restore backup",
                        Some(IconName::RotateCw),
                        BtnTone::Subtle,
                        p,
                    )
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.request_confirm(
                            ConfirmDialog {
                                title: "Restore previous AppManager shortcuts?".into(),
                                message: format!(
                                    "Restores the {count} original desktop launcher(s) backed up on {created}."
                                ),
                                detail: Some("Your app files and personal data remain untouched".into()),
                                confirm_label: "Restore shortcuts".into(),
                                action: ConfirmAction::RestoreMigrationBackup,
                            },
                            cx,
                        );
                    })),
                ),
        );
    }

    let card = div()
        .id("organize-card")
        .w(px(620.0))
        .max_h(px(760.0))
        .rounded(px(12.0))
        .bg(p.bg_elevated)
        .border_1()
        .border_color(p.border_control_hover)
        .shadow_lg()
        .overflow_hidden()
        .flex()
        .flex_col()
        .on_click(|_, _, cx| cx.stop_propagation())
        // Header
        .child(
            h_flex()
                .w_full()
                .px(px(20.0))
                .py(px(16.0))
                .border_b_1()
                .border_color(p.hairline)
                .justify_between()
                .items_start()
                .gap(px(12.0))
                .flex_shrink_0()
                .child(
                    h_flex()
                        .flex_1()
                        .min_w_0()
                        .gap(px(12.0))
                        .items_center()
                        .child(
                            div()
                                .size(px(32.0))
                                .rounded(px(8.0))
                                .bg(p.accent_wash)
                                .border_1()
                                .border_color(p.accent_border)
                                .flex()
                                .items_center()
                                .justify_center()
                                .flex_shrink_0()
                                .child(
                                    Icon::new(IconName::Inbox)
                                        .size(px(15.0))
                                        .text_color(p.accent),
                                ),
                        )
                        .child(
                            v_flex()
                                .flex_1()
                                .min_w_0()
                                .gap(px(2.0))
                                .child(
                                    div()
                                        .text_size(px(15.0))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(p.text_primary)
                                        .child("Organize & Migrate AppImages"),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(p.text_muted)
                                        .child("Choose what Veyra should migrate, move, or clean up. Your app data is never touched."),
                                ),
                        ),
                )
                .child(
                    veyra_icon_btn("org-close", IconName::Close, "Close", false, p)
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.close_organize_modal(cx);
                        })),
                ),
        )
        // Scrollable Body with crisp vertical scrollbar
        .child(
            div()
                .relative()
                .flex_1()
                .min_h_0()
                .w_full()
                .overflow_hidden()
                .child(
                    div()
                        .id("organize-body-scroll")
                        .size_full()
                        .track_scroll(&shell.organize_scroll)
                        .overflow_y_scroll()
                        .px(px(20.0))
                        .py(px(16.0))
                        .child(body),
                )
                .child(Scrollbar::vertical(&shell.organize_scroll)),
        )
        // Footer
        .child(
            h_flex()
                .w_full()
                .px(px(18.0))
                .py(px(12.0))
                .bg(p.bg_secondary)
                .border_t_1()
                .border_color(p.hairline)
                .justify_between()
                .items_center()
                .gap(px(12.0))
                .flex_shrink_0()
                .child(
                    h_flex()
                        .flex_1()
                        .min_w_0()
                        .gap(px(8.0))
                        .items_center()
                        .child(keycap("Esc", p))
                        .child(
                            div()
                                .text_xs()
                                .text_color(p.text_muted)
                                .truncate()
                                .child(footer_summary),
                        ),
                )
                .child(
                    h_flex()
                        .gap(px(8.0))
                        .items_center()
                        .flex_shrink_0()
                        .child(
                            veyra_btn("org-cancel", "Cancel", None, BtnTone::Subtle, p)
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.close_organize_modal(cx);
                                })),
                        )
                        .child(
                            veyra_btn(
                                "org-apply",
                                if running {
                                    "Organizing…"
                                } else {
                                    "Apply changes"
                                },
                                Some(IconName::Check),
                                if total_actions > 0 && !running {
                                    BtnTone::Accent
                                } else {
                                    BtnTone::Subtle
                                },
                                p,
                            )
                            .when(total_actions == 0 || running, |el| el.opacity(0.5))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                if total_actions > 0 && !this.organize_running {
                                    this.execute_organize(cx);
                                }
                            })),
                        ),
                ),
        )
        .with_animation(
            SharedString::from(format!("org-anim-{}", shell.organize_anim_epoch)),
            Animation::new(DIALOG_OPEN).with_easing(ease_out),
            |el, delta| el.opacity(delta).mt(px((1.0 - delta) * 8.0)),
        );

    div()
        .id("organize-backdrop")
        .absolute()
        .inset_0()
        .bg(rgba(0x00000084))
        .flex()
        .items_center()
        .justify_center()
        .p(px(24.0))
        .on_click(cx.listener(|this, _, _, cx| {
            this.close_organize_modal(cx);
        }))
        .child(card)
}
