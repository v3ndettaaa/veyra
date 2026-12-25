use crate::shell::VeyraShell;
use crate::widgets::{card, pill, progress_bar};
use gpui_kit::component::button::Button;
use gpui_kit::component::{IconName, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use veyra_core::format_bytes;

pub fn render_storage(shell: &VeyraShell, cx: &mut Context<VeyraShell>) -> impl IntoElement {
    let p = &shell.palette;
    let pad = shell.config.appearance.density.card_padding();
    let gap = shell.config.appearance.density.section_gap();
    let mono = SharedString::from(shell.resolved_mono_font.clone());

    let total_reclaimable: u64 = shell
        .cleanup_targets
        .iter()
        .map(|t| t.reclaimable_bytes)
        .sum();

    v_flex()
        .w_full()
        .gap(px(gap))
        // Mounted Drives
        .child(
            card(p, pad).child(
                v_flex()
                    .gap(px(10.0))
                    .child(
                        div()
                            .text_sm()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(p.text_primary)
                            .child("Mounted Drives & Partitions"),
                    )
                    .child({
                        let mut list = v_flex().gap(px(10.0));
                        for d in &shell.telemetry_snapshot.disks {
                            let pct = d.usage_percent();
                            let color = if pct > 88.0 {
                                p.danger
                            } else if pct > 72.0 {
                                p.warning
                            } else {
                                p.accent
                            };
                            list = list.child(
                                v_flex()
                                    .gap(px(5.0))
                                    .p(px(10.0))
                                    .rounded(px(7.0))
                                    .bg(p.surface_elevated)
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
                                                        div()
                                                            .text_xs()
                                                            .font_weight(FontWeight::SEMIBOLD)
                                                            .font_family(mono.clone())
                                                            .text_color(p.text_primary)
                                                            .child(d.mount_point.clone()),
                                                    )
                                                    .child(pill(d.fs_type.clone(), p.surface_active, p.text_muted))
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
                                                        "{} / {} ({:.1}%)",
                                                        format_bytes(d.used_bytes),
                                                        format_bytes(d.total_bytes),
                                                        pct
                                                    )),
                                            ),
                                    )
                                    .child(progress_bar(pct, color, p, 7.0)),
                            );
                        }
                        list
                    }),
            ),
        )
        // Smart System Cleaner
        .child(
            card(p, pad).child(
                v_flex()
                    .gap(px(12.0))
                    .child(
                        h_flex()
                            .justify_between()
                            .items_center()
                            .child(
                                v_flex()
                                    .gap(px(2.0))
                                    .child(
                                        h_flex()
                                            .gap(px(8.0))
                                            .items_center()
                                            .child(
                                                div()
                                                    .text_sm()
                                                    .font_weight(FontWeight::SEMIBOLD)
                                                    .text_color(p.text_primary)
                                                    .child("Smart System Cleaner"),
                                            )
                                            .child(pill(
                                                format!("{} reclaimable", format_bytes(total_reclaimable)),
                                                p.accent_soft,
                                                p.accent,
                                            )),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(p.text_muted)
                                            .child("Every target is transparent and safe; privileged actions prompt via Polkit."),
                                    ),
                            )
                            .child(
                                Button::new("cln-rescan")
                                    .small()
                                    .outline()
                                    .icon(IconName::RefreshCw)
                                    .label("Rescan")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.reload_cleaner(cx);
                                    })),
                            ),
                    )
                    .child({
                        let mut rows = v_flex().gap(px(6.0));
                        for (idx, target) in shell.cleanup_targets.iter().enumerate() {
                            let t_clone = target.clone();
                            rows = rows.child(
                                h_flex()
                                    .p(px(10.0))
                                    .rounded(px(7.0))
                                    .bg(p.surface_elevated)
                                    .border_1()
                                    .border_color(p.border_subtle)
                                    .justify_between()
                                    .items_center()
                                    .gap(px(12.0))
                                    .child(
                                        v_flex()
                                            .gap(px(2.0))
                                            .flex_1()
                                            .child(
                                                h_flex()
                                                    .gap(px(6.0))
                                                    .items_center()
                                                    .child(
                                                        div()
                                                            .text_xs()
                                                            .font_weight(FontWeight::MEDIUM)
                                                            .text_color(p.text_primary)
                                                            .child(target.title.clone()),
                                                    )
                                                    .when(target.requires_privilege, |el| {
                                                        el.child(pill("Polkit", p.warning_soft, p.warning))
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
                                            .gap(px(10.0))
                                            .items_center()
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .font_family(mono.clone())
                                                    .text_color(p.text_secondary)
                                                    .child(if target.reclaimable_bytes > 0 {
                                                        format_bytes(target.reclaimable_bytes)
                                                    } else {
                                                        "Check".into()
                                                    }),
                                            )
                                            .child(
                                                Button::new(SharedString::from(format!("clean-{idx}")))
                                                    .xsmall()
                                                    .outline()
                                                    .icon(IconName::Delete)
                                                    .label("Clean")
                                                    .on_click(cx.listener(move |this, _, _, cx| {
                                                        this.run_cleanup(t_clone.clone(), cx);
                                                    })),
                                            ),
                                    ),
                            );
                        }
                        rows
                    })
                    .when(!shell.arch_orphans.is_empty(), |el| {
                        let count = shell.arch_orphans.len();
                        el.child(
                            h_flex()
                                .p(px(10.0))
                                .rounded(px(7.0))
                                .bg(p.warning_soft)
                                .justify_between()
                                .items_center()
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(p.text_primary)
                                        .child(format!(
                                            "{count} orphaned Arch package(s): {}",
                                            shell.arch_orphans.iter().take(6).cloned().collect::<Vec<_>>().join(", ")
                                        )),
                                )
                                .child(
                                    Button::new("clean-orphans")
                                        .xsmall()
                                        .outline()
                                        .label("Remove Orphans")
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.remove_arch_orphans(cx);
                                        })),
                                ),
                        )
                    }),
            ),
        )
}
