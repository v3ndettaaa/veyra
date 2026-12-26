use crate::shell::VeyraShell;
use crate::state::{ConfirmAction, ConfirmDialog};
use crate::widgets::{
    BtnTone, hairline_bar, section_heading, status_dot, tag, veyra_btn, veyra_btn_sm,
};
use gpui_kit::component::{IconName, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use std::path::PathBuf;
use veyra_core::format_bytes;
use veyra_system::SnapshotBackend;

pub fn render_storage(shell: &VeyraShell, cx: &mut Context<VeyraShell>) -> impl IntoElement {
    let p = &shell.palette;
    let mono = SharedString::from(shell.resolved_mono_font.clone());
    let hw = &shell.storage_hw;

    let total_reclaimable: u64 = shell
        .cleanup_targets
        .iter()
        .map(|t| t.reclaimable_bytes)
        .sum();

    let usb_count = hw.disks.iter().filter(|d| d.is_usb()).count();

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
                    })),
                ),
        )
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
