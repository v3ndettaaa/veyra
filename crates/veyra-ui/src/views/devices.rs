use crate::shell::VeyraShell;
use crate::widgets::{
    hairline_bar, meta_row, section_heading, segment_item, segmented_track, setting_row,
    status_dot, tag, veyra_toggle,
};
use gpui_kit::component::slider::Slider;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use veyra_system::PowerProfile;

pub fn render_devices(shell: &VeyraShell, cx: &mut Context<VeyraShell>) -> impl IntoElement {
    let p = &shell.palette;
    let mono = SharedString::from(shell.resolved_mono_font.clone());
    let dev = &shell.devices;

    v_flex()
        .w_full()
        .max_w(px(820.0))
        .mx_auto()
        .gap(px(28.0))
        .child(
            v_flex()
                .pb(px(14.0))
                .border_b_1()
                .border_color(p.hairline)
                .gap(px(3.0))
                .child(
                    div()
                        .text_size(px(23.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(p.text_primary)
                        .child("Devices & Power"),
                )
                .child(
                    div()
                        .text_size(rems(0.82))
                        .text_color(p.text_muted)
                        .child("Audio, displays, brightness and battery health"),
                ),
        )
        // Audio section
        .child(
            v_flex()
                .w_full()
                .child(section_heading("Audio", p))
                .child(setting_row(
                    "Output volume",
                    if dev.audio.muted {
                        "The default output is muted."
                    } else {
                        "Volume of the default output."
                    },
                    h_flex()
                        .gap(px(12.0))
                        .items_center()
                        .child(
                            div().w(px(210.0)).child(
                                Slider::new(&shell.volume_slider)
                                    .horizontal()
                                    .bg(p.accent)
                                    .text_color(rgb(0xF6F6FA)),
                            ),
                        )
                        .child(
                            div()
                                .w(px(38.0))
                                .text_right()
                                .text_xs()
                                .font_family(mono.clone())
                                .text_color(if dev.audio.muted {
                                    p.text_muted
                                } else {
                                    p.text_primary
                                })
                                .child(format!("{}%", dev.audio.volume_percent)),
                        ),
                    p,
                ))
                .child(setting_row(
                    "Audio output enabled",
                    "Mute or unmute the default PipeWire output sink",
                    veyra_toggle("dev-aud-mut", !dev.audio.muted, p)
                        .aria_label("Audio output")
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.toggle_audio_mute(cx);
                        })),
                    p,
                ))
                .child(setting_row(
                    "Microphone active",
                    "Mute or unmute the default input source",
                    veyra_toggle("dev-mic-mut", !dev.audio.mic_muted, p)
                        .aria_label("Microphone")
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.toggle_mic_mute(cx);
                        })),
                    p,
                ))
                .when(!dev.audio.sinks.is_empty(), |el| {
                    let mut sinks = v_flex().w_full().pt(px(10.0)).gap(px(2.0));
                    for sink in &dev.audio.sinks {
                        let id = sink.id.clone();
                        sinks = sinks.child(
                            div()
                                .id(SharedString::from(format!("sink-{}", sink.id)))
                                .px(px(10.0))
                                .py(px(7.0))
                                .rounded(px(6.0))
                                .bg(if sink.is_default {
                                    p.accent_wash
                                } else {
                                    hsla(0., 0., 0., 0.)
                                })
                                .hover(|s| s.bg(p.bg_hover))
                                .cursor_pointer()
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.select_audio_sink(id.clone(), cx);
                                }))
                                .child(
                                    h_flex()
                                        .justify_between()
                                        .items_center()
                                        .child(
                                            h_flex()
                                                .gap(px(8.0))
                                                .items_center()
                                                .child(status_dot(if sink.is_default {
                                                    p.accent
                                                } else {
                                                    p.text_faint
                                                }))
                                                .child(
                                                    div()
                                                        .text_xs()
                                                        .text_color(p.text_primary)
                                                        .child(sink.name.clone()),
                                                ),
                                        )
                                        .when(sink.is_default, |d| {
                                            d.child(tag("Default", p.accent_wash, p.accent))
                                        }),
                                ),
                        );
                    }
                    el.child(sinks)
                }),
        )
        // Displays & Brightness
        .child(
            v_flex()
                .w_full()
                .child(h_flex().justify_between().items_center()
                    .child(section_heading("Displays", p))
                    .child(crate::widgets::veyra_btn_sm("display-management", "Arrange displays", None, crate::widgets::BtnTone::Subtle, p)
                        .on_click(cx.listener(|s, _, _, cx| s.navigate(crate::state::NavSection::Displays, cx)))))
                .when_some(dev.brightness_percent, |el, br| {
                    el.child(setting_row(
                        "Screen brightness",
                        "Backlight level of the built-in display.",
                        h_flex()
                            .gap(px(12.0))
                            .items_center()
                            .child(
                                div().w(px(210.0)).child(
                                    Slider::new(&shell.brightness_slider)
                                        .horizontal()
                                        .bg(p.accent)
                                        .text_color(rgb(0xF6F6FA)),
                                ),
                            )
                            .child(
                                div()
                                    .w(px(38.0))
                                    .text_right()
                                    .text_xs()
                                    .font_family(mono.clone())
                                    .text_color(p.text_primary)
                                    .child(format!("{br}%")),
                            ),
                        p,
                    ))
                })
                .child({
                    let mut list = v_flex().w_full();
                    for disp in &dev.displays {
                        list = list.child(
                            h_flex()
                                .w_full()
                                .px(px(6.0))
                                .py(px(11.0))
                                .rounded(px(6.0))
                                .border_b_1()
                                .border_color(p.hairline)
                                .hover(|s| s.bg(p.bg_hover))
                                .justify_between()
                                .items_center()
                                .child(
                                    v_flex()
                                        .gap(px(1.5))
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
                        );
                    }
                    list
                }),
        )
        // Power & Battery
        .child(
            v_flex()
                .w_full()
                .child(section_heading("Power & battery", p))
                .when_some(dev.power_profile, |el, current| {
                    el.child(setting_row(
                        "Power profile",
                        "Balances performance, thermals, and battery runtime",
                        segmented_track(p).children(PowerProfile::ALL.into_iter().map(|prof| {
                            segment_item(
                                SharedString::from(format!("pwr-{}", prof.cli_name())),
                                prof.label(),
                                current == prof,
                                p,
                            )
                            .on_click(cx.listener(
                                move |this, _, _, cx| {
                                    this.set_power_profile(prof, cx);
                                },
                            ))
                        })),
                        p,
                    ))
                })
                .when(dev.battery.present, |el| {
                    el.child(
                        v_flex()
                            .w_full()
                            .pt(px(12.0))
                            .gap(px(10.0))
                            .child(
                                h_flex()
                                    .justify_between()
                                    .child(div().text_xs().text_color(p.text_secondary).child(
                                        format!("{} · {}", dev.battery.model, dev.battery.status),
                                    ))
                                    .child(
                                        div()
                                            .text_xs()
                                            .font_family(mono.clone())
                                            .text_color(p.text_primary)
                                            .child(format!("{}%", dev.battery.percentage)),
                                    ),
                            )
                            .child(hairline_bar(
                                dev.battery.percentage as f32,
                                p.accent,
                                p,
                                4.0,
                            ))
                            .child(
                                v_flex()
                                    .when_some(dev.battery.health_percent, |m, h| {
                                        m.child(meta_row(
                                            "Health",
                                            format!("{h:.1}%"),
                                            true,
                                            &shell.resolved_mono_font,
                                            p,
                                        ))
                                    })
                                    .when_some(dev.battery.power_watts, |m, w| {
                                        m.child(meta_row(
                                            "Power draw",
                                            format!("{w:.2} W"),
                                            true,
                                            &shell.resolved_mono_font,
                                            p,
                                        ))
                                    })
                                    .when_some(dev.battery.cycle_count, |m, c| {
                                        m.child(meta_row(
                                            "Cycles",
                                            c.to_string(),
                                            true,
                                            &shell.resolved_mono_font,
                                            p,
                                        ))
                                    }),
                            ),
                    )
                }),
        )
}
