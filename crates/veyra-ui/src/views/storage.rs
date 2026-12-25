use crate::shell::VeyraShell;
use crate::state::{ConfirmAction, ConfirmDialog};
use crate::widgets::{
    BtnTone, hairline_bar, section_heading, status_dot, tag, veyra_btn, veyra_btn_sm,
};
use gpui_kit::component::{IconName, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use veyra_core::format_bytes;

pub fn render_storage(shell: &VeyraShell, cx: &mut Context<VeyraShell>) -> impl IntoElement {
    let p = &shell.palette;
    let mono = SharedString::from(shell.resolved_mono_font.clone());

    let total_reclaimable: u64 = shell
        .cleanup_targets
        .iter()
        .map(|t| t.reclaimable_bytes)
        .sum();

    v_flex()
        .w_full()
        .max_w(px(860.0))
        .mx_auto()
        .gap(px(28.0))
        .child(
            h_flex()
                .w_full()
                .pb(px(14.0))
                .border_b_1()
                .border_color(p.hairline)
                .justify_between()
                .items_end()
                .child(
                    v_flex()
                        .gap(px(3.0))
                        .child(
                            div()
                                .text_size(px(23.0))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(p.text_primary)
                                .child("Storage & Clean"),
                        )
                        .child(
                            div()
                                .text_size(rems(0.82))
                                .text_color(p.text_muted)
                                .child(format!(
                                    "Up to {} can be freed by cleaning up files.",
                                    format_bytes(total_reclaimable)
                                )),
                        ),
                )
                .child(
                    veyra_btn("cln-rescan", "Rescan", Some(IconName::RefreshCw), BtnTone::Subtle, p)
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.reload_cleaner(cx);
                        })),
                ),
        )
        // Mounted Drives
        .child({
            let mut col = v_flex().w_full().child(section_heading("Volumes", p));
            for d in &shell.telemetry_snapshot.disks {
                let pct = d.usage_percent();
                let fill = if pct > 88.0 {
                    p.danger
                } else if pct > 74.0 {
                    p.warning
                } else {
                    p.accent
                };
                col = col.child(
                    v_flex()
                        .w_full()
                        .py(px(12.0))
                        .border_b_1()
                        .border_color(p.hairline)
                        .gap(px(6.0))
                        .child(
                            h_flex()
                                .justify_between()
                                .items_center()
                                .child(
                                    h_flex()
                                        .gap(px(8.0))
                                        .items_center()
                                        .child(
                                            div()
                                                .text_xs()
                                                .font_weight(FontWeight::MEDIUM)
                                                .font_family(mono.clone())
                                                .text_color(p.text_primary)
                                                .child(d.mount_point.clone()),
                                        )
                                        .child(tag(d.fs_type.clone(), p.bg_control, p.text_muted))
                                        .child(
                                            div()
                                                .text_xs()
                                                .font_family(mono.clone())
                                                .text_color(p.text_muted)
                                                .child(d.name.clone()),
                                        ),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .font_family(mono.clone())
                                        .text_color(p.text_secondary)
                                        .child(format!(
                                            "{} / {}  ({:.1}%)",
                                            format_bytes(d.used_bytes),
                                            format_bytes(d.total_bytes),
                                            pct
                                        )),
                                ),
                        )
                        .child(hairline_bar(pct, fill, p, 3.5)),
                );
            }
            col
        })
        // System Cleaner rows (Lycoris Advanced/Data style!)
        .child({
            let mut col = v_flex().w_full().child(section_heading("Cleanup", p));
            for (idx, target) in shell.cleanup_targets.iter().enumerate() {
                let t_clone = target.clone();
                col = col.child(
                    h_flex()
                        .w_full()
                        .px(px(6.0))
                        .py(px(13.0))
                        .rounded(px(6.0))
                        .border_b_1()
                        .border_color(p.hairline)
                        .hover(|s| s.bg(p.bg_hover))
                        .justify_between()
                        .items_center()
                        .gap(px(16.0))
                        .child(
                            v_flex()
                                .flex_1()
                                .min_w_0()
                                .gap(px(2.0))
                                .child(
                                    h_flex()
                                        .gap(px(7.0))
                                        .items_center()
                                        .child(
                                            div()
                                                .text_sm()
                                                .text_color(p.text_primary)
                                                .child(target.title.clone()),
                                        )
                                        .when(target.requires_privilege, |el| {
                                            el.child(tag("Polkit", p.bg_control, p.text_muted))
                                        }),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(p.text_muted)
                                        .child(target.description.clone()),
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
                                        .child(if target.reclaimable_bytes > 0 {
                                            format_bytes(target.reclaimable_bytes)
                                        } else {
                                            "Inspect".into()
                                        }),
                                )
                                .child(
                                    veyra_btn_sm(
                                        SharedString::from(format!("clean-{idx}")),
                                        "Clear",
                                        None,
                                        BtnTone::Subtle,
                                        p,
                                    )
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        let size_note = if t_clone.reclaimable_bytes > 0 {
                                            Some(format!(
                                                "Frees approximately {}{}",
                                                format_bytes(t_clone.reclaimable_bytes),
                                                if t_clone.requires_privilege {
                                                    " · requires Polkit authorization"
                                                } else {
                                                    ""
                                                }
                                            ))
                                        } else if t_clone.requires_privilege {
                                            Some("Requires Polkit authorization".into())
                                        } else {
                                            None
                                        };
                                        this.request_confirm(
                                            ConfirmDialog {
                                                title: format!("Clear {}?", t_clone.title),
                                                message: t_clone.description.clone(),
                                                detail: size_note,
                                                confirm_label: "Clear now".into(),
                                                action: ConfirmAction::RunCleanup(t_clone.clone()),
                                            },
                                            cx,
                                        );
                                    })),
                                ),
                        ),
                );
            }

            if !shell.arch_orphans.is_empty() {
                let count = shell.arch_orphans.len();
                col = col.child(
                    h_flex()
                        .w_full()
                        .px(px(6.0))
                        .py(px(13.0))
                        .rounded(px(6.0))
                        .border_b_1()
                        .border_color(p.hairline)
                        .hover(|s| s.bg(p.bg_hover))
                        .justify_between()
                        .items_center()
                        .gap(px(16.0))
                        .child(
                            v_flex()
                                .flex_1()
                                .min_w_0()
                                .gap(px(2.0))
                                .child(
                                    h_flex()
                                        .gap(px(7.0))
                                        .items_center()
                                        .child(status_dot(p.warning))
                                        .child(
                                            div()
                                                .text_sm()
                                                .text_color(p.text_primary)
                                                .child(format!("{count} orphaned Arch package(s)")),
                                        ),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .font_family(mono)
                                        .text_color(p.text_muted)
                                        .truncate()
                                        .child(
                                            shell
                                                .arch_orphans
                                                .iter()
                                                .take(8)
                                                .cloned()
                                                .collect::<Vec<_>>()
                                                .join(", "),
                                        ),
                                ),
                        )
                        .child(
                            veyra_btn_sm("clean-orphans", "Remove", None, BtnTone::Subtle, p)
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    let preview = this
                                        .arch_orphans
                                        .iter()
                                        .take(10)
                                        .cloned()
                                        .collect::<Vec<_>>()
                                        .join(", ");
                                    this.request_confirm(
                                        ConfirmDialog {
                                            title: format!(
                                                "Remove {count} orphaned Arch package(s)?"
                                            ),
                                            message: "Runs pacman -Rns on packages no longer required by any installed software.".into(),
                                            detail: Some(preview),
                                            confirm_label: "Remove orphans".into(),
                                            action: ConfirmAction::RemoveArchOrphans,
                                        },
                                        cx,
                                    );
                                })),
                        ),
                );
            }
            col
        })
}
