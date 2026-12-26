use crate::shell::VeyraShell;
use crate::state::{ConfirmAction, ConfirmDialog, StorageTab};
use crate::widgets::{
    BtnTone, hairline_bar, section_heading, segment_item, segmented_track, status_dot, tag,
    veyra_btn, veyra_btn_sm,
};
use gpui_kit::component::{Icon, IconName, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use std::path::{Path, PathBuf};
use veyra_core::format_bytes;
use veyra_system::{DiskUsageReport, SnapshotBackend, quick_scan_roots};

pub fn render_storage(shell: &VeyraShell, cx: &mut Context<VeyraShell>) -> impl IntoElement {
    let p = &shell.palette;
    let hw = &shell.storage_hw;

    let total_reclaimable: u64 = shell
        .cleanup_targets
        .iter()
        .map(|t| t.reclaimable_bytes)
        .sum();

    let usb_count = hw.disks.iter().filter(|d| d.is_usb()).count();
    let is_analyzer = shell.storage_tab == StorageTab::Analyzer;

    v_flex()
        .w_full()
        .max_w(px(860.0))
        .mx_auto()
        .gap(px(24.0))
        .pb(px(28.0))
        .child(
            v_flex()
                .w_full()
                .pb(px(14.0))
                .border_b_1()
                .border_color(p.hairline)
                .gap(px(12.0))
                .child(
                    h_flex()
                        .w_full()
                        .justify_between()
                        .items_end()
                        .gap(px(12.0))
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
                                            "{} drive(s){} · up to {} reclaimable",
                                            hw.disks.len(),
                                            if usb_count > 0 {
                                                format!(" ({usb_count} removable)")
                                            } else {
                                                String::new()
                                            },
                                            format_bytes(total_reclaimable)
                                        )),
                                ),
                        )
                        .child(
                            h_flex()
                                .gap(px(8.0))
                                .items_center()
                                .child(segmented_track(p).children(StorageTab::ALL.into_iter().map(
                                    |tab| {
                                        segment_item(
                                            SharedString::from(format!("st-tab-{}", tab.label())),
                                            tab.label(),
                                            shell.storage_tab == tab,
                                            p,
                                        )
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.storage_tab = tab;
                                            if tab == StorageTab::Analyzer
                                                && this.disk_usage.is_none()
                                                && !this.disk_usage_loading
                                            {
                                                let root = this.disk_usage_root.clone();
                                                this.scan_disk_usage_path(root, false, cx);
                                            }
                                            cx.notify();
                                        }))
                                    },
                                )))
                                .child(
                                    veyra_btn(
                                        "cln-rescan",
                                        "Rescan",
                                        Some(IconName::RefreshCw),
                                        BtnTone::Subtle,
                                        p,
                                    )
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.reload_cleaner(cx);
                                        this.reload_storage_hw(cx);
                                        if this.storage_tab == StorageTab::Analyzer {
                                            let root = this.disk_usage_root.clone();
                                            this.scan_disk_usage_path(root, true, cx);
                                        }
                                    })),
                                ),
                        ),
                ),
        )
        .child(if is_analyzer {
            render_disk_analyzer(shell, cx).into_any_element()
        } else {
            render_storage_overview(shell, usb_count, cx).into_any_element()
        })
}

fn render_storage_overview(
    shell: &VeyraShell,
    usb_count: usize,
    cx: &mut Context<VeyraShell>,
) -> impl IntoElement {
    let p = &shell.palette;
    let mono = SharedString::from(shell.resolved_mono_font.clone());
    let hw = &shell.storage_hw;

    v_flex()
        .w_full()
        .gap(px(28.0))
        // Mounted Volumes (capacity overview)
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
                let mp_open = PathBuf::from(&d.mount_point);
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
                                .gap(px(12.0))
                                .child(
                                    h_flex()
                                        .gap(px(8.0))
                                        .items_center()
                                        .min_w_0()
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
                                                .truncate()
                                                .child(d.name.clone()),
                                        ),
                                )
                                .child(
                                    h_flex()
                                        .gap(px(10.0))
                                        .items_center()
                                        .flex_shrink_0()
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
                                        )
                                        .child(
                                            veyra_btn_sm(
                                                SharedString::from(format!(
                                                    "vol-open-{}",
                                                    d.mount_point
                                                )),
                                                "Open",
                                                Some(IconName::FolderOpen),
                                                BtnTone::Ghost,
                                                p,
                                            )
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.open_folder(&mp_open, cx);
                                            })),
                                        ),
                                ),
                        )
                        .child(hairline_bar(pct, fill, p, 3.5)),
                );
            }
            col
        })
        // Physical Drives & Removable USB Management
        .when(!hw.disks.is_empty(), |el| {
            let mut col = v_flex()
                .w_full()
                .gap(px(10.0))
                .child(
                    h_flex()
                        .w_full()
                        .justify_between()
                        .items_center()
                        .child(section_heading("Drives & removable media", p))
                        .when(usb_count > 0, |row| {
                            row.child(tag(
                                format!("{usb_count} USB"),
                                p.accent_wash,
                                p.accent,
                            ))
                        }),
                );

            for (d_idx, disk) in hw.disks.iter().enumerate() {
                let is_usb = disk.is_usb();
                let disk_eject = disk.clone();
                let mut disk_card = v_flex()
                    .w_full()
                    .rounded(px(8.0))
                    .bg(p.bg_secondary)
                    .border_1()
                    .border_color(p.hairline)
                    .overflow_hidden()
                    .child(
                        h_flex()
                            .w_full()
                            .px(px(14.0))
                            .py(px(10.0))
                            .border_b_1()
                            .border_color(p.hairline)
                            .justify_between()
                            .items_center()
                            .gap(px(10.0))
                            .child(
                                h_flex()
                                    .gap(px(8.0))
                                    .items_center()
                                    .min_w_0()
                                    .child(status_dot(if is_usb {
                                        p.accent
                                    } else {
                                        p.text_muted
                                    }))
                                    .child(
                                        div()
                                            .text_sm()
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(p.text_primary)
                                            .truncate()
                                            .child(disk.model.clone()),
                                    )
                                    .when(is_usb, |r| {
                                        r.child(tag("USB", p.accent_wash, p.accent))
                                    })
                                    .when_some(disk.transport.clone().filter(|_| !is_usb), |r, t| {
                                        r.child(tag(
                                            t.to_uppercase(),
                                            p.bg_control,
                                            p.text_muted,
                                        ))
                                    })
                                    .child(
                                        div()
                                            .text_xs()
                                            .font_family(mono.clone())
                                            .text_color(p.text_muted)
                                            .child(format!("{} · {}", disk.dev_path, disk.size)),
                                    ),
                            )
                            .when(is_usb && hw.udisksctl_available, |r| {
                                r.child(
                                    veyra_btn_sm(
                                        SharedString::from(format!("disk-eject-{d_idx}")),
                                        "Safe eject",
                                        None,
                                        BtnTone::Subtle,
                                        p,
                                    )
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        let m = disk_eject.model.clone();
                                        let dev = disk_eject.dev_path.clone();
                                        this.request_confirm(
                                            ConfirmDialog {
                                                title: format!("Safely eject {m}?"),
                                                message: "Unmounts all partitions on this removable drive and powers it down safely.".into(),
                                                detail: Some(dev),
                                                confirm_label: "Eject drive".into(),
                                                action: ConfirmAction::EjectDisk(Box::new(
                                                    disk_eject.clone(),
                                                )),
                                            },
                                            cx,
                                        );
                                    })),
                                )
                            }),
                    );

                let part_count = disk.partitions.len();
                for (p_idx, part) in disk.partitions.iter().enumerate() {
                    let mounted_at = part.primary_mount().map(String::from);
                    let dev_mount = part.dev_path.clone();
                    let dev_unmount = part.dev_path.clone();
                    let is_critical = part.is_system_critical();
                    let can_mount =
                        mounted_at.is_none() && part.is_mountable_fs() && hw.udisksctl_available;
                    let can_unmount =
                        mounted_at.is_some() && !is_critical && hw.udisksctl_available;

                    let title = if let Some(lbl) = &part.label {
                        format!("{lbl} ({})", part.name)
                    } else {
                        part.name.clone()
                    };

                    let extra_mounts = part
                        .mount_points
                        .iter()
                        .filter(|m| !m.is_empty() && m.as_str() != "[SWAP]")
                        .count()
                        .saturating_sub(1);
                    let mount_desc = match &mounted_at {
                        Some(mp) if extra_mounts > 0 => {
                            format!("Mounted at {mp} (+{extra_mounts} subvolumes)")
                        }
                        Some(mp) => format!("Mounted at {mp}"),
                        None => "Not mounted".to_string(),
                    };

                    disk_card = disk_card.child(
                        h_flex()
                            .w_full()
                            .px(px(14.0))
                            .py(px(9.0))
                            .when(p_idx + 1 < part_count, |r| {
                                r.border_b_1().border_color(p.hairline)
                            })
                            .hover(|s| s.bg(p.bg_hover))
                            .justify_between()
                            .items_center()
                            .gap(px(12.0))
                            .child(
                                h_flex()
                                    .gap(px(8.0))
                                    .items_center()
                                    .min_w_0()
                                    .child(
                                        div()
                                            .text_xs()
                                            .font_family(mono.clone())
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(p.text_primary)
                                            .child(title),
                                    )
                                    .when_some(part.fs_type.clone(), |r, fs| {
                                        r.child(tag(fs, p.bg_control, p.text_muted))
                                    })
                                    .child(
                                        div()
                                            .text_xs()
                                            .font_family(mono.clone())
                                            .text_color(p.text_muted)
                                            .child(part.size.clone()),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(p.text_muted)
                                            .truncate()
                                            .child(mount_desc),
                                    ),
                            )
                            .child(
                                h_flex()
                                    .gap(px(6.0))
                                    .items_center()
                                    .flex_shrink_0()
                                    .when_some(mounted_at.clone(), |r, mp| {
                                        let path = PathBuf::from(mp);
                                        r.child(
                                            veyra_btn_sm(
                                                SharedString::from(format!(
                                                    "part-open-{d_idx}-{p_idx}"
                                                )),
                                                "Open",
                                                Some(IconName::FolderOpen),
                                                BtnTone::Subtle,
                                                p,
                                            )
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.open_folder(&path, cx);
                                            })),
                                        )
                                    })
                                    .when(can_mount, |r| {
                                        r.child(
                                            veyra_btn_sm(
                                                SharedString::from(format!(
                                                    "part-mnt-{d_idx}-{p_idx}"
                                                )),
                                                "Mount",
                                                None,
                                                BtnTone::Accent,
                                                p,
                                            )
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.mount_partition(dev_mount.clone(), cx);
                                            })),
                                        )
                                    })
                                    .when(can_unmount, |r| {
                                        r.child(
                                            veyra_btn_sm(
                                                SharedString::from(format!(
                                                    "part-umnt-{d_idx}-{p_idx}"
                                                )),
                                                "Unmount",
                                                None,
                                                BtnTone::Subtle,
                                                p,
                                            )
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.unmount_partition(dev_unmount.clone(), cx);
                                            })),
                                        )
                                    }),
                            ),
                    );
                }

                col = col.child(disk_card);
            }
            el.child(col)
        })
        // Btrfs Subvolumes & System Snapshots
        .when(
            hw.has_btrfs
                || matches!(
                    hw.snapshot_backend,
                    Some(SnapshotBackend::Snapper | SnapshotBackend::Timeshift)
                ),
            |el| {
                let backend = hw.snapshot_backend.unwrap_or(SnapshotBackend::BtrfsDirect);
                let can_create = matches!(
                    backend,
                    SnapshotBackend::Snapper | SnapshotBackend::Timeshift
                );
                let compression = hw
                    .btrfs_subvolumes
                    .first()
                    .and_then(|s| s.compression.clone());

                let mut box_col = v_flex()
                    .w_full()
                    .gap(px(12.0))
                    .child(
                        h_flex()
                            .w_full()
                            .justify_between()
                            .items_center()
                            .gap(px(10.0))
                            .child(
                                h_flex()
                                    .gap(px(8.0))
                                    .items_center()
                                    .child(section_heading("Btrfs & snapshots", p))
                                    .child(tag(backend.label(), p.accent_wash, p.accent))
                                    .when_some(compression, |r, c| {
                                        r.child(tag(c, p.bg_control, p.text_muted))
                                    }),
                            )
                            .child(if can_create {
                                veyra_btn_sm(
                                    "snap-create",
                                    "Create snapshot",
                                    Some(IconName::Plus),
                                    BtnTone::Accent,
                                    p,
                                )
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    let note = format!(
                                        "Veyra snapshot ({})",
                                        chrono::Local::now().format("%Y-%m-%d %H:%M")
                                    );
                                    this.request_confirm(
                                        ConfirmDialog {
                                            title: format!(
                                                "Create {} snapshot?",
                                                backend.label()
                                            ),
                                            message: "Creates a point-in-time Btrfs restore point before major system changes.".into(),
                                            detail: Some(note.clone()),
                                            confirm_label: "Create snapshot".into(),
                                            action: ConfirmAction::CreateSnapshot {
                                                backend,
                                                note,
                                            },
                                        },
                                        cx,
                                    );
                                }))
                                .into_any_element()
                            } else {
                                h_flex()
                                    .gap(px(6.0))
                                    .child(
                                        veyra_btn_sm(
                                            "snap-install-snapper",
                                            "Install Snapper",
                                            Some(IconName::ArrowDown),
                                            BtnTone::Subtle,
                                            p,
                                        )
                                        .on_click(cx.listener(|this, _, window, cx| {
                                            this.open_discover_with_query(
                                                "snapper".into(),
                                                window,
                                                cx,
                                            );
                                        })),
                                    )
                                    .child(
                                        veyra_btn_sm(
                                            "snap-install-timeshift",
                                            "Install Timeshift",
                                            Some(IconName::ArrowDown),
                                            BtnTone::Subtle,
                                            p,
                                        )
                                        .on_click(cx.listener(|this, _, window, cx| {
                                            this.open_discover_with_query(
                                                "timeshift".into(),
                                                window,
                                                cx,
                                            );
                                        })),
                                    )
                                    .into_any_element()
                            }),
                    );

                if !hw.btrfs_subvolumes.is_empty() {
                    let mut sub_row = h_flex().w_full().gap(px(6.0)).flex_wrap();
                    for sv in &hw.btrfs_subvolumes {
                        sub_row = sub_row.child(tag(
                            format!("{} → {}", sv.subvol_name, sv.target),
                            p.bg_control,
                            p.text_secondary,
                        ));
                    }
                    box_col = box_col.child(sub_row);
                }

                if !hw.snapshots.is_empty() {
                    let mut snap_list = v_flex().w_full();
                    for snap in hw.snapshots.iter().take(8) {
                        snap_list = snap_list.child(
                            h_flex()
                                .w_full()
                                .py(px(8.0))
                                .border_b_1()
                                .border_color(p.hairline)
                                .justify_between()
                                .items_center()
                                .gap(px(12.0))
                                .child(
                                    h_flex()
                                        .gap(px(8.0))
                                        .items_center()
                                        .min_w_0()
                                        .child(tag(snap.id.clone(), p.bg_control, p.text_primary))
                                        .child(
                                            div()
                                                .text_xs()
                                                .text_color(p.text_primary)
                                                .truncate()
                                                .child(if snap.description.is_empty() {
                                                    snap.kind.clone()
                                                } else {
                                                    snap.description.clone()
                                                }),
                                        ),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .font_family(mono.clone())
                                        .text_color(p.text_muted)
                                        .flex_shrink_0()
                                        .child(snap.date.clone()),
                                ),
                        );
                    }
                    box_col = box_col.child(snap_list);
                } else if !can_create {
                    box_col = box_col.child(
                        div()
                            .text_xs()
                            .text_color(p.text_muted)
                            .child("Your root disk uses Btrfs subvolumes. Install Snapper or Timeshift from Discover to create one-click system snapshots before updates."),
                    );
                }

                el.child(box_col)
            },
        )
        // System Cleaner rows (Lycoris Advanced/Data style!)
        .child({
            let mut col = v_flex()
                .w_full()
                .child(
                    v_flex()
                        .w_full()
                        .gap(px(3.0))
                        .pb(px(6.0))
                        .child(section_heading("Safe cleanup", p))
                        .child(
                            div()
                                .text_xs()
                                .text_color(p.text_muted)
                                .child("Only clears regenerable caches, orphaned packages or Flatpak runtimes, and Trash — never removes personal files or app settings."),
                        ),
                );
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

fn render_disk_analyzer(shell: &VeyraShell, cx: &mut Context<VeyraShell>) -> impl IntoElement {
    let p = &shell.palette;
    let mono = SharedString::from(shell.resolved_mono_font.clone());
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("/"));
    let quick_roots = quick_scan_roots();
    let current_root = shell.disk_usage_root.clone();
    let can_go_up = current_root != home && current_root.starts_with(&home);
    let parent_path = current_root.parent().map(|pp| pp.to_path_buf());

    let palette_slices = [p.accent, p.info, p.success, p.warning, p.danger];

    v_flex()
        .w_full()
        .gap(px(18.0))
        // Quick root bar + show hidden toggle
        .child(
            h_flex()
                .w_full()
                .justify_between()
                .items_center()
                .gap(px(10.0))
                .flex_wrap()
                .child(
                    h_flex()
                        .gap(px(6.0))
                        .items_center()
                        .flex_wrap()
                        .children(quick_roots.into_iter().enumerate().map(|(i, qr)| {
                            let active = current_root == qr.path;
                            let target = qr.path.clone();
                            div()
                                .id(SharedString::from(format!("da-root-{i}")))
                                .px(px(10.0))
                                .py(px(5.0))
                                .rounded(px(6.0))
                                .cursor_pointer()
                                .bg(if active {
                                    p.accent_wash
                                } else {
                                    p.bg_control
                                })
                                .border_1()
                                .border_color(if active { p.accent } else { p.hairline })
                                .hover(|s| {
                                    s.bg(if active {
                                        p.accent_wash_hover
                                    } else {
                                        p.bg_hover
                                    })
                                })
                                .text_xs()
                                .font_weight(if active {
                                    FontWeight::MEDIUM
                                } else {
                                    FontWeight::NORMAL
                                })
                                .text_color(if active { p.accent } else { p.text_secondary })
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.scan_disk_usage_path(target.clone(), false, cx);
                                }))
                                .child(qr.label)
                        })),
                )
                .child(
                    veyra_btn_sm(
                        "da-toggle-hidden",
                        if shell.disk_usage_show_hidden {
                            "Showing hidden"
                        } else {
                            "Hidden masked"
                        },
                        Some(if shell.disk_usage_show_hidden {
                            IconName::Eye
                        } else {
                            IconName::EyeOff
                        }),
                        BtnTone::Ghost,
                        p,
                    )
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.disk_usage_show_hidden = !this.disk_usage_show_hidden;
                        cx.notify();
                    })),
                ),
        )
        // Calm safety guarantee bar
        .child(
            h_flex()
                .w_full()
                .px(px(12.0))
                .py(px(9.0))
                .rounded(px(7.0))
                .bg(p.bg_secondary)
                .border_1()
                .border_color(p.hairline)
                .gap(px(9.0))
                .items_center()
                .child(Icon::new(IconName::Info).size(px(14.0)).text_color(p.accent).flex_shrink_0())
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .text_xs()
                        .text_color(p.text_secondary)
                        .child("Read-only explorer — system, hidden, config, and core user folders are protected. Eligible user items can only be moved reversibly to Trash."),
                ),
        )
        // Breadcrumb & current directory toolbar
        .child({
            let open_cur = current_root.clone();
            let crumbs = build_breadcrumbs(&current_root, &home);
            let mut crumb_row = h_flex().flex_1().min_w_0().gap(px(4.0)).items_center().flex_wrap();
            for (idx, (label, path)) in crumbs.into_iter().enumerate() {
                if idx > 0 {
                    crumb_row = crumb_row.child(
                        div().text_xs().text_color(p.text_muted).child("›"),
                    );
                }
                let is_here = path == current_root;
                crumb_row = crumb_row.child(
                    div()
                        .id(SharedString::from(format!("da-crumb-{idx}")))
                        .px(px(6.0))
                        .py(px(3.0))
                        .rounded(px(5.0))
                        .text_xs()
                        .font_family(mono.clone())
                        .font_weight(if is_here {
                            FontWeight::MEDIUM
                        } else {
                            FontWeight::NORMAL
                        })
                        .text_color(if is_here {
                            p.text_primary
                        } else {
                            p.text_secondary
                        })
                        .when(!is_here, |el| {
                            el.cursor_pointer()
                                .hover(|s| s.bg(p.bg_hover).text_color(p.text_primary))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.scan_disk_usage_path(path.clone(), false, cx);
                                }))
                        })
                        .child(label),
                );
            }

            h_flex()
                .w_full()
                .justify_between()
                .items_center()
                .gap(px(10.0))
                .child(crumb_row)
                .child(
                    h_flex()
                        .gap(px(6.0))
                        .items_center()
                        .flex_shrink_0()
                        .when(shell.disk_usage_loading, |el| {
                            let lbl = match shell.disk_usage_progress {
                                Some((done, total)) if total > 0 => {
                                    format!("Scanning {done}/{total}…")
                                }
                                _ => "Scanning…".to_string(),
                            };
                            el.child(tag(lbl, p.accent_wash, p.accent))
                        })
                        .when(can_go_up && parent_path.is_some(), |el| {
                            let up = parent_path.clone().unwrap();
                            el.child(
                                veyra_btn_sm("da-up", "Up", None, BtnTone::Subtle, p).on_click(
                                    cx.listener(move |this, _, _, cx| {
                                        this.scan_disk_usage_path(up.clone(), false, cx);
                                    }),
                                ),
                            )
                        })
                        .child(
                            veyra_btn_sm(
                                "da-open-cur",
                                "Open folder",
                                Some(IconName::FolderOpen),
                                BtnTone::Ghost,
                                p,
                            )
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.open_folder(&open_cur, cx);
                            })),
                        ),
                )
        })
        // Main analyzer content
        .child(if let Some(err) = &shell.disk_usage_error {
            div()
                .w_full()
                .p(px(16.0))
                .rounded(px(8.0))
                .bg(p.bg_secondary)
                .border_1()
                .border_color(p.hairline)
                .text_sm()
                .text_color(p.danger)
                .child(err.clone())
                .into_any_element()
        } else if let Some(report) = &shell.disk_usage {
            render_disk_usage_report(report, shell.disk_usage_show_hidden, &palette_slices, shell, cx)
                .into_any_element()
        } else {
            div()
                .w_full()
                .p(px(28.0))
                .rounded(px(8.0))
                .bg(p.bg_secondary)
                .border_1()
                .border_color(p.hairline)
                .text_sm()
                .text_color(p.text_muted)
                .child("Scanning folder sizes on this filesystem (read-only)…")
                .into_any_element()
        })
}

fn render_disk_usage_report(
    report: &DiskUsageReport,
    show_hidden: bool,
    palette_slices: &[Hsla; 5],
    shell: &VeyraShell,
    cx: &mut Context<VeyraShell>,
) -> impl IntoElement {
    let p = &shell.palette;
    let mono = SharedString::from(shell.resolved_mono_font.clone());

    let visible_entries: Vec<_> = report
        .entries
        .iter()
        .filter(|e| show_hidden || !e.is_hidden)
        .collect();

    let visible_total: u64 = visible_entries.iter().map(|e| e.size_bytes).sum();

    // Top 5 breakdown slices + "Other"
    let top_slices: Vec<_> = visible_entries
        .iter()
        .filter(|e| e.size_bytes > 0)
        .take(5)
        .collect();
    let top_sum: u64 = top_slices.iter().map(|e| e.size_bytes).sum();
    let other_bytes = visible_total.saturating_sub(top_sum);

    let mut seg_bar = h_flex()
        .w_full()
        .h(px(10.0))
        .rounded_full()
        .bg(p.bg_control)
        .overflow_hidden()
        .gap(px(1.5));

    let mut legend = h_flex().w_full().gap(px(14.0)).flex_wrap();

    if visible_total > 0 {
        for (idx, item) in top_slices.iter().enumerate() {
            let color = palette_slices[idx % palette_slices.len()];
            let pct = (item.size_bytes as f64 / visible_total as f64 * 100.0) as f32;
            if pct >= 0.4 {
                seg_bar = seg_bar.child(
                    div()
                        .h_full()
                        .bg(color)
                        .w(relative(pct / 100.0))
                        .min_w(px(3.0)),
                );
            }
            legend = legend.child(
                h_flex()
                    .gap(px(6.0))
                    .items_center()
                    .child(status_dot(color))
                    .child(
                        div()
                            .text_xs()
                            .text_color(p.text_secondary)
                            .child(item.name.clone()),
                    )
                    .child(
                        div()
                            .text_xs()
                            .font_family(mono.clone())
                            .text_color(p.text_muted)
                            .child(format!("{:.1}%", pct)),
                    ),
            );
        }
        if other_bytes > 0 {
            let pct = (other_bytes as f64 / visible_total as f64 * 100.0) as f32;
            if pct >= 0.4 {
                seg_bar = seg_bar.child(
                    div()
                        .h_full()
                        .bg(p.text_muted.opacity(0.35))
                        .w(relative(pct / 100.0))
                        .min_w(px(3.0)),
                );
            }
            legend = legend.child(
                h_flex()
                    .gap(px(6.0))
                    .items_center()
                    .child(status_dot(p.text_muted))
                    .child(div().text_xs().text_color(p.text_muted).child("Other"))
                    .child(
                        div()
                            .text_xs()
                            .font_family(mono.clone())
                            .text_color(p.text_muted)
                            .child(format!("{:.1}%", pct)),
                    ),
            );
        }
    }

    let mut items_card = v_flex()
        .w_full()
        .rounded(px(8.0))
        .bg(p.bg_secondary)
        .border_1()
        .border_color(p.hairline)
        .overflow_hidden();

    let display_limit = 40usize;
    let slice_len = visible_entries.len().min(display_limit);

    if slice_len == 0 {
        items_card = items_card.child(
            div()
                .p(px(18.0))
                .text_xs()
                .text_color(p.text_muted)
                .child("This folder is empty."),
        );
    } else {
        for (idx, entry) in visible_entries.iter().take(display_limit).enumerate() {
            let is_last = idx + 1 == slice_len && visible_entries.len() <= display_limit;
            let bar_pct = if visible_total > 0 {
                (entry.size_bytes as f64 / visible_total as f64 * 100.0) as f32
            } else {
                0.0
            };
            let fill = if idx < 5 && entry.size_bytes > 0 {
                palette_slices[idx]
            } else {
                p.accent
            };

            let drill_path = entry.path.clone();
            let open_path = if entry.is_dir {
                entry.path.clone()
            } else {
                entry
                    .path
                    .parent()
                    .map(|pp| pp.to_path_buf())
                    .unwrap_or_else(|| entry.path.clone())
            };
            let can_trash = entry.safety.is_allowed() && report.trash_tool_available;
            let trash_path = entry.path.clone();
            let trash_name = entry.name.clone();
            let trash_size = entry.size_bytes;

            let row_main = h_flex()
                .flex_1()
                .min_w_0()
                .gap(px(10.0))
                .items_center()
                .child(
                    div()
                        .w(px(8.0))
                        .h(px(8.0))
                        .rounded_full()
                        .flex_shrink_0()
                        .bg(if entry.is_dir { fill } else { p.text_muted.opacity(0.5) }),
                )
                .child(
                    v_flex()
                        .flex_1()
                        .min_w_0()
                        .gap(px(5.0))
                        .child(
                            h_flex()
                                .w_full()
                                .justify_between()
                                .items_center()
                                .gap(px(10.0))
                                .child(
                                    h_flex()
                                        .flex_1()
                                        .min_w_0()
                                        .gap(px(6.0))
                                        .items_center()
                                        .child(
                                            div()
                                                .text_sm()
                                                .font_weight(if entry.is_dir {
                                                    FontWeight::MEDIUM
                                                } else {
                                                    FontWeight::NORMAL
                                                })
                                                .text_color(p.text_primary)
                                                .truncate()
                                                .child(if entry.is_dir {
                                                    format!("{}/", entry.name)
                                                } else {
                                                    entry.name.clone()
                                                }),
                                        )
                                        .when(!entry.safety.is_allowed(), |el| {
                                            el.child(tag("Protected", p.bg_control, p.text_muted))
                                        }),
                                )
                                .child(
                                    h_flex()
                                        .gap(px(10.0))
                                        .items_center()
                                        .flex_shrink_0()
                                        .when(entry.is_dir && entry.item_count > 0, |el| {
                                            el.child(
                                                div()
                                                    .text_xs()
                                                    .text_color(p.text_muted)
                                                    .child(format!(
                                                        "{} files",
                                                        format_count(entry.item_count)
                                                    )),
                                            )
                                        })
                                        .child(
                                            div()
                                                .text_xs()
                                                .font_family(mono.clone())
                                                .font_weight(FontWeight::MEDIUM)
                                                .text_color(p.text_primary)
                                                .child(format_bytes(entry.size_bytes)),
                                        )
                                        .child(
                                            div()
                                                .w(px(44.0))
                                                .text_right()
                                                .text_xs()
                                                .font_family(mono.clone())
                                                .text_color(p.text_muted)
                                                .child(format!("{:.1}%", bar_pct)),
                                        ),
                                ),
                        )
                        .child(hairline_bar(bar_pct, fill, p, 3.0)),
                );

            items_card = items_card.child(
                h_flex()
                    .w_full()
                    .px(px(14.0))
                    .py(px(10.0))
                    .when(!is_last, |el| el.border_b_1().border_color(p.hairline))
                    .hover(|s| s.bg(p.bg_hover))
                    .justify_between()
                    .items_center()
                    .gap(px(12.0))
                    .child(
                        div()
                            .id(SharedString::from(format!("da-row-{idx}")))
                            .flex_1()
                            .min_w_0()
                            .when(entry.is_dir, |el| {
                                el.cursor_pointer().on_click(cx.listener(move |this, _, _, cx| {
                                    this.scan_disk_usage_path(drill_path.clone(), false, cx);
                                }))
                            })
                            .child(row_main),
                    )
                    .child(
                        h_flex()
                            .gap(px(6.0))
                            .items_center()
                            .flex_shrink_0()
                            .child(
                                veyra_btn_sm(
                                    SharedString::from(format!("da-open-{idx}")),
                                    "Open",
                                    Some(IconName::FolderOpen),
                                    BtnTone::Ghost,
                                    p,
                                )
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.open_folder(&open_path, cx);
                                })),
                            )
                            .when(can_trash, |el| {
                                el.child(
                                    veyra_btn_sm(
                                        SharedString::from(format!("da-trash-{idx}")),
                                        "Trash",
                                        None,
                                        BtnTone::Subtle,
                                        p,
                                    )
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.request_confirm(
                                            ConfirmDialog {
                                                title: format!("Move \"{trash_name}\" to Trash?"),
                                                message: "Moves this item to your desktop Trash (~/.local/share/Trash) so you can restore it anytime. Nothing is permanently erased.".into(),
                                                detail: Some(format!(
                                                    "{} · {}",
                                                    trash_path.display(),
                                                    format_bytes(trash_size)
                                                )),
                                                confirm_label: "Move to Trash".into(),
                                                action: ConfirmAction::TrashDiskItem {
                                                    path: trash_path.clone(),
                                                    label: trash_name.clone(),
                                                },
                                            },
                                            cx,
                                        );
                                    })),
                                )
                            }),
                    ),
            );
        }

        if visible_entries.len() > display_limit {
            items_card = items_card.child(
                div()
                    .px(px(14.0))
                    .py(px(9.0))
                    .text_xs()
                    .text_color(p.text_muted)
                    .child(format!(
                        "+ {} smaller item(s) not listed",
                        visible_entries.len() - display_limit
                    )),
            );
        }
    }

    let visible_large: Vec<_> = report
        .largest_files
        .iter()
        .filter(|f| show_hidden || !f.relative_path.split('/').any(|s| s.starts_with('.')))
        .collect();

    v_flex()
        .w_full()
        .gap(px(22.0))
        // Summary + segmented bar card
        .child(
            v_flex()
                .w_full()
                .p(px(16.0))
                .rounded(px(8.0))
                .bg(p.bg_secondary)
                .border_1()
                .border_color(p.hairline)
                .gap(px(12.0))
                .child(
                    h_flex()
                        .w_full()
                        .justify_between()
                        .items_baseline()
                        .gap(px(12.0))
                        .child(
                            h_flex()
                                .gap(px(10.0))
                                .items_baseline()
                                .child(
                                    div()
                                        .text_size(px(22.0))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .font_family(mono.clone())
                                        .text_color(p.text_primary)
                                        .child(format_bytes(visible_total)),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(p.text_muted)
                                        .child(format!(
                                            "{} files across {} items",
                                            format_count(report.scanned_files),
                                            format_count(visible_entries.len() as u64)
                                        )),
                                ),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(p.text_muted)
                                .child("Click any folder to inspect inside"),
                        ),
                )
                .child(seg_bar)
                .child(legend),
        )
        // Folder & item rows
        .child(
            v_flex()
                .w_full()
                .gap(px(8.0))
                .child(section_heading("Folders & items", p))
                .child(items_card),
        )
        // Largest individual files
        .when(!visible_large.is_empty(), |el| {
            let mut large_card = v_flex()
                .w_full()
                .rounded(px(8.0))
                .bg(p.bg_secondary)
                .border_1()
                .border_color(p.hairline)
                .overflow_hidden();

            let count = visible_large.len();
            for (idx, file) in visible_large.iter().enumerate() {
                let is_last = idx + 1 == count;
                let parent_open = file
                    .path
                    .parent()
                    .map(|pp| pp.to_path_buf())
                    .unwrap_or_else(|| report.root.clone());
                let can_trash = file.safety.is_allowed() && report.trash_tool_available;
                let t_path = file.path.clone();
                let t_name = file.name.clone();
                let t_size = file.size_bytes;

                large_card = large_card.child(
                    h_flex()
                        .w_full()
                        .px(px(14.0))
                        .py(px(10.0))
                        .when(!is_last, |r| r.border_b_1().border_color(p.hairline))
                        .hover(|s| s.bg(p.bg_hover))
                        .justify_between()
                        .items_center()
                        .gap(px(12.0))
                        .child(
                            v_flex()
                                .flex_1()
                                .min_w_0()
                                .gap(px(2.0))
                                .child(
                                    h_flex()
                                        .gap(px(6.0))
                                        .items_center()
                                        .child(
                                            div()
                                                .text_sm()
                                                .font_weight(FontWeight::MEDIUM)
                                                .text_color(p.text_primary)
                                                .truncate()
                                                .child(file.name.clone()),
                                        )
                                        .when(!file.safety.is_allowed(), |r| {
                                            r.child(tag("Protected", p.bg_control, p.text_muted))
                                        }),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .font_family(mono.clone())
                                        .text_color(p.text_muted)
                                        .truncate()
                                        .child(file.relative_path.clone()),
                                ),
                        )
                        .child(
                            h_flex()
                                .gap(px(8.0))
                                .items_center()
                                .flex_shrink_0()
                                .child(
                                    div()
                                        .text_xs()
                                        .font_family(mono.clone())
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(p.text_primary)
                                        .child(format_bytes(file.size_bytes)),
                                )
                                .child(
                                    veyra_btn_sm(
                                        SharedString::from(format!("da-lf-open-{idx}")),
                                        "Open",
                                        Some(IconName::FolderOpen),
                                        BtnTone::Ghost,
                                        p,
                                    )
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.open_folder(&parent_open, cx);
                                    })),
                                )
                                .when(can_trash, |r| {
                                    r.child(
                                        veyra_btn_sm(
                                            SharedString::from(format!("da-lf-trash-{idx}")),
                                            "Trash",
                                            None,
                                            BtnTone::Subtle,
                                            p,
                                        )
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.request_confirm(
                                                ConfirmDialog {
                                                    title: format!("Move \"{t_name}\" to Trash?"),
                                                    message: "Moves this file to your desktop Trash (~/.local/share/Trash) so you can restore it anytime. Nothing is permanently erased.".into(),
                                                    detail: Some(format!(
                                                        "{} · {}",
                                                        t_path.display(),
                                                        format_bytes(t_size)
                                                    )),
                                                    confirm_label: "Move to Trash".into(),
                                                    action: ConfirmAction::TrashDiskItem {
                                                        path: t_path.clone(),
                                                        label: t_name.clone(),
                                                    },
                                                },
                                                cx,
                                            );
                                        })),
                                    )
                                }),
                        ),
                );
            }

            el.child(
                v_flex()
                    .w_full()
                    .gap(px(8.0))
                    .child(section_heading("Largest files (≥ 10 MiB)", p))
                    .child(large_card),
            )
        })
}

fn format_count(n: u64) -> String {
    let s = n.to_string();
    let mut out = String::with_capacity(s.len() + s.len() / 3);
    for (idx, ch) in s.chars().enumerate() {
        if idx > 0 && (s.len() - idx).is_multiple_of(3) {
            out.push(',');
        }
        out.push(ch);
    }
    out
}

fn build_breadcrumbs(current: &Path, home: &Path) -> Vec<(String, PathBuf)> {
    if let Ok(rel) = current.strip_prefix(home) {
        let mut out = vec![("~".to_string(), home.to_path_buf())];
        let mut acc = home.to_path_buf();
        for comp in rel.components() {
            acc.push(comp.as_os_str());
            out.push((comp.as_os_str().to_string_lossy().into_owned(), acc.clone()));
        }
        return out;
    }
    vec![(current.display().to_string(), current.to_path_buf())]
}
