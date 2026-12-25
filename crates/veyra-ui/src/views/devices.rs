use crate::shell::VeyraShell;
use crate::widgets::{card, filter_chip, meta_row, pill, progress_bar};
use gpui_kit::component::button::Button;
use gpui_kit::component::{IconName, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use veyra_system::PowerProfile;

pub fn render_devices(shell: &VeyraShell, cx: &mut Context<VeyraShell>) -> impl IntoElement {
    let p = &shell.palette;
    let pad = shell.config.appearance.density.card_padding();
    let gap = shell.config.appearance.density.section_gap();
    let mono = SharedString::from(shell.resolved_mono_font.clone());
    let dev = &shell.devices;

    v_flex()
        .w_full()
        .gap(px(gap))
        // Audio card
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
                                    .child(
                                        div()
                                            .text_sm()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(p.text_primary)
                                            .child("Audio (PipeWire / WirePlumber)"),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(p.text_muted)
                                            .child("Master output volume, mute state, and default audio sink"),
                                    ),
                            )
                            .child(
                                h_flex()
                                    .gap(px(6.0))
                                    .child(
                                        Button::new("aud-mute")
                                            .small()
                                            .outline()
                                            .label(if dev.audio.muted { "Unmute" } else { "Mute" })
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.toggle_audio_mute(cx);
                                            })),
                                    )
                                    .child(
                                        Button::new("mic-mute")
                                            .small()
                                            .outline()
                                            .icon(IconName::Mic)
                                            .label(if dev.audio.mic_muted {
                                                "Mic Muted"
                                            } else {
                                                "Mic Live"
                                            })
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.toggle_mic_mute(cx);
                                            })),
                                    ),
                            ),
                    )
                    .child(
                        v_flex()
                            .gap(px(8.0))
                            .child(
                                h_flex()
                                    .justify_between()
                                    .child(div().text_xs().text_color(p.text_secondary).child("Master Output Volume"))
                                    .child(
                                        div()
                                            .text_xs()
                                            .font_family(mono.clone())
                                            .text_color(p.text_primary)
                                            .child(format!("{}%", dev.audio.volume_percent)),
                                    ),
                            )
                            .child(progress_bar(
                                dev.audio.volume_percent as f32,
                                if dev.audio.muted { p.text_muted } else { p.accent },
                                p,
                                8.0,
                            ))
                            .child(
                                h_flex()
                                    .gap(px(6.0))
                                    .children([0u8, 20, 40, 60, 80, 100].into_iter().map(|pct| {
                                        filter_chip(
                                            SharedString::from(format!("vol-set-{pct}")),
                                            format!("{pct}%"),
                                            dev.audio.volume_percent.abs_diff(pct) <= 4,
                                            p,
                                        )
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.set_volume(pct, cx);
                                        }))
                                    })),
                            ),
                    )
                    .when(!dev.audio.sinks.is_empty(), |el| {
                        let mut sink_row = v_flex().gap(px(4.0));
                        for sink in &dev.audio.sinks {
                            let id = sink.id.clone();
                            sink_row = sink_row.child(
                                div()
                                    .id(SharedString::from(format!("sink-{}", sink.id)))
                                    .px(px(10.0))
                                    .py(px(7.0))
                                    .rounded(px(6.0))
                                    .bg(if sink.is_default {
                                        p.surface_active
                                    } else {
                                        p.surface_elevated
                                    })
                                    .hover(|s| s.bg(p.surface_hover))
                                    .cursor_pointer()
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.select_audio_sink(id.clone(), cx);
                                    }))
                                    .child(
                                        h_flex()
                                            .justify_between()
                                            .items_center()
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .text_color(p.text_primary)
                                                    .child(sink.name.clone()),
                                            )
                                            .when(sink.is_default, |d| {
                                                d.child(pill("Default", p.accent_soft, p.accent))
                                            }),
                                    ),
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
                                        .child("OUTPUT DEVICES"),
                                )
                                .child(sink_row),
                        )
                    }),
            ),
        )
        // Display + Power split row
        .child(
            h_flex()
                .w_full()
                .gap(px(gap))
                .items_start()
                .child(
                    card(p, pad).flex_1().min_w_0().overflow_hidden().child(
                        v_flex()
                            .gap(px(10.0))
                            .child(
                                div()
                                    .text_sm()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(p.text_primary)
                                    .child("Displays & Brightness"),
                            )
                            .when_some(dev.brightness_percent, |el, br| {
                                el.child(
                                    v_flex()
                                        .gap(px(6.0))
                                        .child(
                                            h_flex()
                                                .justify_between()
                                                .child(div().text_xs().text_color(p.text_secondary).child("Screen Backlight"))
                                                .child(
                                                    div()
                                                        .text_xs()
                                                        .font_family(mono.clone())
                                                        .text_color(p.text_primary)
                                                        .child(format!("{br}%")),
                                                ),
                                        )
                                        .child(progress_bar(br as f32, p.warning, p, 7.0))
                                        .child(h_flex().gap(px(6.0)).children(
                                            [15u8, 35, 55, 75, 100].into_iter().map(|pct| {
                                                filter_chip(
                                                    SharedString::from(format!("br-{pct}")),
                                                    format!("{pct}%"),
                                                    br.abs_diff(pct) <= 5,
                                                    p,
                                                )
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    this.set_brightness(pct, cx);
                                                }))
                                            }),
                                        )),
                                )
                            })
                            .child({
                                let mut list = v_flex().gap(px(6.0));
                                for disp in &dev.displays {
                                    list = list.child(
                                        div()
                                            .p(px(8.0))
                                            .rounded(px(7.0))
                                            .bg(p.surface_elevated)
                                            .border_1()
                                            .border_color(p.border_subtle)
                                            .child(
                                                h_flex()
                                                    .justify_between()
                                                    .items_center()
                                                    .child(
                                                        v_flex()
                                                            .child(
                                                                div()
                                                                    .text_xs()
                                                                    .font_weight(FontWeight::MEDIUM)
                                                                    .font_family(mono.clone())
                                                                    .text_color(p.text_primary)
                                                                    .child(disp.name.clone()),
                                                            )
                                                            .child(
                                                                div()
                                                                    .text_xs()
                                                                    .text_color(p.text_muted)
                                                                    .truncate()
                                                                    .child(disp.description.clone()),
                                                            ),
                                                    )
                                                    .child(
                                                        div()
                                                            .text_xs()
                                                            .font_family(mono.clone())
                                                            .text_color(p.text_secondary)
                                                            .child(format!(
                                                                "{} @ {} ({})",
                                                                disp.resolution, disp.refresh_hz, disp.scale
                                                            )),
                                                    ),
                                            ),
                                    );
                                }
                                list
                            }),
                    ),
                )
                .child(
                    card(p, pad).flex_1().min_w_0().overflow_hidden().child(
                        v_flex()
                            .gap(px(10.0))
                            .child(
                                h_flex()
                                    .justify_between()
                                    .items_center()
                                    .child(
                                        div()
                                            .text_sm()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(p.text_primary)
                                            .child("Power & Battery"),
                                    )
                                    .when(dev.battery.present, |el| {
                                        el.child(pill(
                                            format!("{}% · {}", dev.battery.percentage, dev.battery.status),
                                            p.success_soft,
                                            p.success,
                                        ))
                                    }),
                            )
                            .when(dev.battery.present, |el| {
                                el.child(progress_bar(
                                    dev.battery.percentage as f32,
                                    p.success,
                                    p,
                                    8.0,
                                ))
                                .child(
                                    v_flex()
                                        .child(meta_row("Battery", dev.battery.model.clone(), false, &shell.resolved_mono_font, p))
                                        .when_some(dev.battery.health_percent, |m, h| {
                                            m.child(meta_row("Battery Health", format!("{h:.1}%"), true, &shell.resolved_mono_font, p))
                                        })
                                        .when_some(dev.battery.power_watts, |m, w| {
                                            m.child(meta_row("Power Draw", format!("{w:.2} W"), true, &shell.resolved_mono_font, p))
                                        })
                                        .when_some(dev.battery.cycle_count, |m, c| {
                                            m.child(meta_row("Cycle Count", c.to_string(), true, &shell.resolved_mono_font, p))
                                        }),
                                )
                            })
                            .when_some(dev.power_profile, |el, current| {
                                el.child(
                                    v_flex()
                                        .gap(px(6.0))
                                        .child(
                                            div()
                                                .text_xs()
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .text_color(p.text_muted)
                                                .child("POWER PROFILE"),
                                        )
                                        .child(h_flex().gap(px(6.0)).children(
                                            PowerProfile::ALL.into_iter().map(|prof| {
                                                filter_chip(
                                                    SharedString::from(format!("pwr-{}", prof.cli_name())),
                                                    prof.label(),
                                                    current == prof,
                                                    p,
                                                )
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    this.set_power_profile(prof, cx);
                                                }))
                                            }),
                                        )),
                                )
                            }),
                    ),
                ),
        )
}
