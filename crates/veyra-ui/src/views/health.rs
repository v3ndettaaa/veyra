use crate::shell::VeyraShell;
use crate::state::{ConfirmAction, ConfirmDialog, FontHubTab, NavSection, ServiceTab, StorageTab};
use crate::widgets::{BtnTone, section_heading, veyra_btn, veyra_btn_sm};
use gpui_kit::component::{IconName, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use veyra_system::health::{Area, Check, Level, scan};

#[derive(Default)]
pub struct Doctor {
    checks: Vec<Check>,
    pub(crate) busy: bool,
    last: String,
    issues_only: bool,
}

impl Doctor {
    pub fn issue_count(&self) -> Option<usize> {
        let count = self
            .checks
            .iter()
            .filter(|c| c.level <= Level::Warning)
            .count();
        (count > 0).then_some(count)
    }
}

impl VeyraShell {
    pub fn scan_health(&mut self, cx: &mut Context<Self>) {
        if self.health.busy {
            return;
        }
        self.health.busy = true;
        let mut snapshot = self.telemetry_snapshot.clone();
        let duplicates = self.appimage_inventory_ready.then(|| {
            self.appimage_report
                .duplicates
                .iter()
                .map(|d| d.reclaimable_bytes)
                .sum()
        });
        use veyra_system::cleaner::CleanupKind;
        let caches = (!self.cleanup_targets.is_empty()).then(|| {
            self.cleanup_targets
                .iter()
                .filter(|t| {
                    matches!(
                        t.kind,
                        CleanupKind::Thumbnails
                            | CleanupKind::AurHelperCache
                            | CleanupKind::PacmanCache
                    )
                })
                .map(|t| t.reclaimable_bytes)
                .sum()
        });
        cx.notify();
        cx.spawn(async move |this, cx| {
            let checks = smol::unblock(move || {
                if snapshot.memory_total == 0 {
                    snapshot = veyra_system::SystemTelemetry::new().sample();
                }
                scan(&snapshot, duplicates, caches)
            })
            .await;
            let _ = this.update(cx, |shell, cx| {
                shell.health.checks = checks;
                shell.health.busy = false;
                shell.health.last = chrono::Local::now().format("%H:%M:%S").to_string();
                if shell.health.issue_count().is_none() {
                    shell.health.issues_only = false;
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn review_check(&mut self, area: Area, cx: &mut Context<Self>) {
        let section = match area {
            Area::Services => {
                self.service_tab = ServiceTab::System;
                self.reload_services(cx);
                NavSection::Services
            }
            Area::Storage => {
                self.storage_tab = StorageTab::Overview;
                self.reload_cleaner(cx);
                NavSection::StorageCleaner
            }
            Area::Devices => NavSection::DevicesPower,
            Area::Packages => NavSection::Updates,
            Area::Monitor => NavSection::Monitor,
            Area::Network | Area::Security => NavSection::Connectivity,
            Area::Printers => NavSection::Printers,
            Area::Applications => NavSection::Applications,
            Area::Startup => NavSection::Startup,
            Area::Appearance => NavSection::Appearance,
            Area::AppImages => NavSection::AppImages,
            Area::Fonts => {
                self.set_font_hub_tab(FontHubTab::Defaults, cx);
                NavSection::Fonts
            }
        };
        self.navigate(section, cx);
    }
}

pub fn render(shell: &VeyraShell, cx: &mut Context<VeyraShell>) -> impl IntoElement {
    let p = &shell.palette;
    let d = &shell.health;
    let description = if d.busy {
        "Checking local services and hardware…".into()
    } else {
        format!(
            "Last scan at {}  ·  Read-only checks. Review findings before making changes.",
            d.last
        )
    };
    let mut page = v_flex()
        .w_full()
        .max_w(px(840.))
        .gap(px(14.))
        .child(
            h_flex()
                .justify_between()
                .child(
                    div()
                        .text_size(px(23.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child("Veyra Doctor"),
                )
                .when(!d.busy, |el| {
                    el.child(
                        veyra_btn(
                            "scan-health",
                            "Scan again",
                            Some(IconName::RefreshCw),
                            BtnTone::Accent,
                            p,
                        )
                        .on_click(cx.listener(|s, _, _, cx| s.scan_health(cx))),
                    )
                }),
        )
        .child(
            div()
                .text_sm()
                .text_color(p.text_secondary)
                .child(description),
        );
    if d.checks.is_empty() && d.busy {
        return page.child(crate::widgets::loading_rows(
            "Checking your system…",
            p,
            shell.config.general.reduce_motion,
        ));
    }
    if d.checks.is_empty() {
        return page;
    }
    let mut summary = h_flex().w_full().gap(px(8.));
    for (level, name, color) in [
        (Level::Critical, "Critical", p.danger),
        (Level::Warning, "Warnings", p.warning),
        (Level::Healthy, "Healthy", p.success),
        (Level::Unknown, "Unavailable", p.text_muted),
    ] {
        let count = d.checks.iter().filter(|c| c.level == level).count();
        summary = summary.child(
            v_flex()
                .flex_1()
                .gap(px(4.))
                .p(px(12.))
                .rounded(px(9.))
                .bg(p.bg_surface)
                .border_1()
                .border_color(p.hairline)
                .child(
                    div()
                        .text_size(px(22.))
                        .text_color(if count == 0 { p.text_muted } else { color })
                        .child(count.to_string()),
                )
                .child(div().text_xs().text_color(p.text_secondary).child(name)),
        );
    }
    page = page.child(summary).child(
        h_flex()
            .justify_between()
            .child(section_heading("Diagnostics", p))
            .when(d.issue_count().is_some(), |el| {
                el.child(
                    veyra_btn_sm(
                        "health-filter",
                        if d.issues_only {
                            "Show all"
                        } else {
                            "Issues only"
                        },
                        None,
                        BtnTone::Subtle,
                        p,
                    )
                    .on_click(cx.listener(|s, _, _, cx| {
                        s.health.issues_only = !s.health.issues_only;
                        cx.notify();
                    })),
                )
            }),
    );
    let mut rows = v_flex().w_full();
    for check in &d.checks {
        if d.issues_only && check.level > Level::Warning {
            continue;
        }
        let (label, color) = match check.level {
            Level::Critical => ("Critical", p.danger),
            Level::Warning => ("Warning", p.warning),
            Level::Healthy => ("Healthy", p.success),
            Level::Unknown => ("Unavailable", p.text_muted),
        };
        let area = check.area;
        let mut row = h_flex()
            .gap(px(12.))
            .border_b_1()
            .border_color(p.hairline)
            .py(px(11.))
            .child(div().w(px(90.)).text_xs().text_color(color).child(label))
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .gap(px(4.))
                    .child(
                        div()
                            .text_sm()
                            .font_weight(FontWeight::MEDIUM)
                            .child(check.name),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(p.text_secondary)
                            .child(check.detail.clone()),
                    ),
            );
        if area == Area::AppImages
            && check.level == Level::Warning
            && !shell.appimage_report.duplicates.is_empty()
        {
            let clean = veyra_btn_sm("doctor-duplicates", "Clean up", None, BtnTone::Subtle, p);
            row = row.child(clean.on_click(cx.listener(|s, _, _, cx| {
                let dialog = ConfirmDialog {
                    title: "Clean duplicate AppImages?".into(),
                    message:
                        "Keep the newest managed copy in each group and delete the older copies."
                            .into(),
                    detail: Some(format!(
                        "{} duplicate groups",
                        s.appimage_report.duplicates.len()
                    )),
                    confirm_label: "Clean up".into(),
                    action: ConfirmAction::CleanDuplicateAppImages,
                };
                s.request_confirm(dialog, cx);
            })));
        }
        let review = veyra_btn_sm(
            check.name,
            "Review",
            Some(IconName::ArrowRight),
            BtnTone::Ghost,
            p,
        );
        rows = rows.child(
            row.child(review.on_click(cx.listener(move |s, _, _, cx| s.review_check(area, cx)))),
        );
    }
    page.child(rows)
}
