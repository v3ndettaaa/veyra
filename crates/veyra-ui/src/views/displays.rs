use crate::{shell::VeyraShell, state::NavSection, widgets::*};
use gpui_kit::component::{IconName, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use std::time::{Duration, Instant};
use veyra_system::displays::{self, Backend, Layout, Mode, Preview};
use veyra_theme::VeyraPalette;

#[derive(Default)]
pub struct Panel {
    original: Option<Layout>,
    draft: Option<Layout>,
    selected: usize,
    pub busy: bool,
    drag: Option<Drag>,
    pub preview: Option<Preview>,
    seconds: u64,
    epoch: u64,
    notice: String,
    error: bool,
    expanded: bool,
}
#[derive(Clone, Copy)]
struct Frame {
    scale: f32,
    left: f32,
    top: f32,
}
struct Drag {
    start: Point<Pixels>,
    x: i32,
    y: i32,
    frame: Frame,
}
#[derive(Clone, Copy)]
enum Edit {
    Mode(Mode),
    Scale(f64),
    Rotate(u8),
    Align(bool),
    Reset,
}
impl Panel {
    pub fn editing(&self) -> bool {
        self.busy || self.preview.is_some() || self.original != self.draft
    }
    fn load(&mut self, result: Result<Layout, String>) {
        self.busy = false;
        self.drag = None;
        match result {
            Ok(data) => {
                let name = self
                    .draft
                    .as_ref()
                    .and_then(|d| d.screens.get(self.selected))
                    .map(|o| &o.name);
                self.selected = data
                    .screens
                    .iter()
                    .position(|o| Some(&o.name) == name)
                    .unwrap_or(0);
                self.original = Some(data.clone());
                self.draft = Some(data);
            }
            Err(e) => {
                self.original = None;
                self.draft = None;
                self.error = true;
                self.notice = e
            }
        }
    }
    fn edit(&mut self, change: Edit) {
        if self.busy || self.preview.is_some() {
            return;
        }
        self.notice.clear();
        self.drag = None;
        let Some(layout) = &mut self.draft else {
            return;
        };
        let o = &mut layout.screens[self.selected];
        let previous = o.size();
        match change {
            Edit::Reset => {
                self.draft = self.original.clone();
                return;
            }
            Edit::Align(vertical) => layout.align(vertical),
            Edit::Mode(mode) => {
                o.mode = mode;
                self.expanded = false;
            }
            Edit::Scale(scale) => o.scale = scale,
            Edit::Rotate(angle) => o.rotation = angle,
        }
        layout.resize(self.selected, previous);
        layout.normalize();
    }
    fn move_to(&mut self, point: Point<Pixels>) {
        if let (Some(d), Some(l)) = (&self.drag, &mut self.draft) {
            if (point.x - d.start.x).abs() < px(3.) && (point.y - d.start.y).abs() < px(3.) {
                l.place(self.selected, d.x, d.y, 0);
                return;
            }
            let scale = d.frame.scale;
            let x = d.x + (f32::from(point.x - d.start.x) / scale).round() as i32;
            let y = d.y + (f32::from(point.y - d.start.y) / scale).round() as i32;
            l.place(self.selected, x, y, (14. / scale) as i32);
        }
    }
    pub(crate) fn drop_screen(&mut self) {
        if let (Some(d), Some(l)) = (self.drag.take(), &mut self.draft) {
            if l.overlap() {
                let o = &l.screens[self.selected];
                let (w, h) = o.size();
                let center = (o.x + w / 2, o.y + h / 2);
                let other = l.screens.iter().enumerate().position(|(i, v)| {
                    let (a, b) = v.size();
                    i != self.selected
                        && (v.x..v.x + a).contains(&center.0)
                        && (v.y..v.y + b).contains(&center.1)
                });
                l.place(self.selected, d.x, d.y, 0);
                if let Some(j) = other {
                    let o = &l.screens[j];
                    let (x, y) = (o.x, o.y);
                    let (a, b) = o.size();
                    let mut next = l.clone();
                    if d.x + w <= x || x + a <= d.x {
                        let left = d.x.min(x);
                        next.screens[self.selected].x = if d.x < x { left + a } else { left };
                        next.screens[j].x = if d.x < x { left } else { left + w };
                    } else {
                        let top = d.y.min(y);
                        next.screens[self.selected].y = if d.y < y { top + b } else { top };
                        next.screens[j].y = if d.y < y { top } else { top + h };
                    }
                    if !next.overlap() {
                        *l = next;
                    }
                }
            }
            l.normalize();
        }
    }
}
impl VeyraShell {
    pub fn refresh_displays(&mut self, cx: &mut Context<Self>) {
        if self.displays.editing() {
            return;
        }
        self.displays.busy = true;
        self.displays.notice.clear();
        cx.notify();
        cx.spawn(async move |this, cx| {
            let result =
                smol::unblock(move || displays::scan().map_err(|e| format!("{e:#}"))).await;
            let _ = this.update(cx, |s, cx| {
                s.displays.load(result);
                cx.notify();
            });
        })
        .detach();
    }
    fn test_displays(&mut self, cx: &mut Context<Self>) {
        let d = &mut self.displays;
        let (Some(before), Some(after)) = (d.original.clone(), d.draft.clone()) else {
            return;
        };
        if d.busy || d.preview.is_some() || before == after {
            return;
        }
        d.busy = true;
        d.notice.clear();
        d.epoch += 1;
        let epoch = d.epoch;
        cx.notify();
        cx.spawn(async move |this, cx| {
            let result = smol::unblock(move || {
                Preview::begin(&before, &after).map_err(|e| format!("{e:#}"))
            })
            .await;
            let start = Instant::now();
            let running = this
                .update(cx, |s, cx| {
                    let d = &mut s.displays;
                    d.busy = false;
                    match result {
                        Ok(preview) => {
                            d.preview = Some(preview);
                            d.seconds = displays::TIMEOUT;
                            if s.active_section != NavSection::Displays {
                                s.finish_displays(false, cx);
                            }
                        }
                        Err(e) => {
                            d.error = true;
                            d.notice = e;
                            cx.notify();
                            return false;
                        }
                    }
                    cx.notify();
                    true
                })
                .unwrap_or(false);
            if !running {
                return;
            }
            loop {
                smol::Timer::after(Duration::from_millis(300)).await;
                if !this
                    .update(cx, |s, cx| {
                        let d = &mut s.displays;
                        if d.preview.is_none() || d.epoch != epoch {
                            return false;
                        }
                        let remaining = displays::TIMEOUT.saturating_sub(start.elapsed().as_secs());
                        if remaining == 0 {
                            s.finish_displays(false, cx);
                            return false;
                        }
                        if remaining != d.seconds {
                            d.seconds = remaining;
                            cx.notify()
                        }
                        true
                    })
                    .unwrap_or(false)
                {
                    break;
                }
            }
        })
        .detach();
    }
    pub fn finish_displays(&mut self, keep: bool, cx: &mut Context<Self>) {
        let Some(preview) = self.displays.preview.take() else {
            return;
        };
        self.displays.busy = true;
        cx.notify();
        cx.spawn(async move |this, cx| {
            let (result, live) = smol::unblock(move || {
                let result = preview.finish(keep).map_err(|e| format!("{e:#}"));
                (result, displays::scan().map_err(|e| format!("{e:#}")))
            })
            .await;
            let _ = this.update(cx, |s, cx| {
                let d = &mut s.displays;
                d.error = result.is_err();
                d.notice = match result {
                    Ok(()) if keep => {
                        "Layout kept for this session. Your configuration files are unchanged."
                            .into()
                    }
                    Ok(()) => "Preview ended. Showing the current layout.".into(),
                    Err(e) => e,
                };
                d.load(live);
                s.reload_devices(cx);
                cx.notify()
            });
        })
        .detach();
    }
}

// A dark workspace with a fixed coordinate frame for the duration of each drag.
fn diagram(
    s: &VeyraShell,
    layout: &Layout,
    width: f32,
    cx: &mut Context<VeyraShell>,
) -> Stateful<Div> {
    let d = &s.displays;
    let (x, y, w, h) = layout.bounds();
    let scale = ((width - 88.) / w as f32).min(168. / h as f32);
    let frame = d.drag.as_ref().map(|d| d.frame).unwrap_or(Frame {
        scale,
        left: (width - w as f32 * scale) / 2. - x as f32 * scale,
        top: 117. - (y as f32 + h as f32 * 0.5) * scale,
    });
    let movable = !layout.locked() && layout.screens.len() > 1 && !d.busy && d.preview.is_none();
    let mut board = div()
        .id("layout-canvas")
        .relative()
        .w_full()
        .h(px(246.))
        .rounded(px(14.))
        .overflow_hidden()
        .border_1()
        .border_color(rgb(0x304350))
        .bg(linear_gradient(
            135.,
            linear_color_stop(rgb(0x142431), 0.),
            linear_color_stop(rgb(0x0b101a), 1.),
        ))
        .child(
            canvas(
                |_, _, _| (),
                |bounds, _, window, _| {
                    let mut x = bounds.left() + px(16.);
                    while x < bounds.right() {
                        let mut y = bounds.top() + px(15.);
                        while y < bounds.bottom() {
                            window.paint_quad(fill(
                                Bounds::new(point(x, y), size(px(1.5), px(1.5))),
                                rgba(0x8ad9ff33),
                            ));
                            y += px(20.);
                        }
                        x += px(20.);
                    }
                },
            )
            .size_full(),
        )
        .on_mouse_move(cx.listener(|s, e: &MouseMoveEvent, _, cx| {
            if s.displays.drag.is_some() {
                if e.dragging() {
                    s.displays.move_to(e.position)
                } else {
                    s.displays.drop_screen()
                }
                cx.notify()
            }
        }))
        .on_mouse_up(
            MouseButton::Left,
            cx.listener(|s, ev: &MouseUpEvent, _, cx| {
                if s.displays.drag.is_some() {
                    s.displays.move_to(ev.position);
                    s.displays.drop_screen();
                    cx.notify()
                }
            }),
        )
        .on_mouse_up_out(
            MouseButton::Left,
            cx.listener(|s, _, _, cx| {
                if s.displays.drag.is_some() {
                    s.displays.drop_screen();
                    cx.notify()
                }
            }),
        );
    let selected = d.selected;
    for i in (0..layout.screens.len())
        .filter(|&i| i != selected)
        .chain(std::iter::once(selected))
    {
        let o = &layout.screens[i];
        let active = i == selected;
        let (w, h) = o.size();
        let (x, y) = (o.x, o.y);
        let (sw, sh) = (
            (w as f32 * frame.scale - 5.).max(12.),
            (h as f32 * frame.scale - 5.).max(12.),
        );
        let (top, bottom, tint) = match i % 4 {
            0 => (0x114155, 0x18867e, 0x8affda),
            1 => (0x242459, 0x7351ab, 0xebc6ff),
            2 => (0x133460, 0x306ab7, 0x91d6ff),
            _ => (0x682f4d, 0xb95b58, 0xffd1a4),
        };
        let label = if sw > 118. && sh > 76. {
            format!("{}   ·   {}", o.name, o.mode.size())
        } else {
            o.name.clone()
        };
        let border = if active && layout.overlap() {
            rgb(0xffbe82)
        } else if active {
            rgb(0x7efae1)
        } else {
            rgb(0x506279)
        };
        let display = div()
            .id(("physical-display", i))
            .role(Role::Button)
            .aria_label(format!("Display {} {}", i + 1, o.name))
            .absolute()
            .left(px(frame.left + x as f32 * frame.scale + 2.))
            .top(px(frame.top + y as f32 * frame.scale + 2.))
            .w(px(sw))
            .h(px(sh))
            .rounded(px(9.))
            .bg(rgb(0x090e18))
            .border_2()
            .border_color(border)
            .p(px(4.))
            .cursor_pointer()
            .when(movable, |el| el.cursor(CursorStyle::OpenHand))
            .hover(|el| el.border_color(rgb(0xc8fff5)))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |s, e: &MouseDownEvent, _, cx| {
                    s.displays.selected = i;
                    s.displays.expanded = false;
                    if movable {
                        s.displays.drag = Some(Drag {
                            start: e.position,
                            x,
                            y,
                            frame,
                        });
                    }
                    cx.notify();
                }),
            )
            .child(
                div()
                    .size_full()
                    .relative()
                    .overflow_hidden()
                    .rounded(px(4.))
                    .bg(linear_gradient(
                        150.,
                        linear_color_stop(rgb(top), 0.),
                        linear_color_stop(rgb(bottom), 1.),
                    ))
                    .child(
                        svg()
                            .data(include_bytes!("../../../../assets/horizon.svg"))
                            .absolute()
                            .bottom_0()
                            .left_0()
                            .w_full()
                            .h(px((sw * 0.22).min(sh * 0.54)))
                            .text_color(rgb(tint).opacity(0.72)),
                    )
                    .child(
                        v_flex()
                            .size_full()
                            .items_center()
                            .justify_center()
                            .gap(px(2.))
                            .text_color(rgb(0xffffff))
                            .child(
                                div()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_size(px((sh * 0.32).clamp(14., 46.)))
                                    .child((i + 1).to_string()),
                            )
                            .when(sw > 72. && sh > 58., |el| {
                                el.child(
                                    div()
                                        .text_size(px(11.))
                                        .rounded(px(6.))
                                        .bg(rgba(0x08101c88))
                                        .px(px(6.))
                                        .py(px(2.))
                                        .child(label),
                                )
                            }),
                    ),
            );
        board = board.child(display);
    }
    let hint = if layout.locked() {
        "Read only  ·  Mirroring or advanced display settings detected".into()
    } else if layout.screens.len() == 1 {
        "One active display".into()
    } else if d.drag.is_some() {
        let o = &layout.screens[selected];
        format!("{}   ·   X {}    Y {}", o.name, o.x, o.y)
    } else {
        "Drag to arrange   ·   Drop on a display to swap".into()
    };
    board.child(
        div()
            .absolute()
            .bottom(px(8.))
            .left(px(14.))
            .text_xs()
            .text_color(rgb(0xb5c9db))
            .child(hint),
    )
}

fn option(
    id: impl Into<ElementId>,
    label: String,
    selected: bool,
    change: Edit,
    p: &VeyraPalette,
    cx: &mut Context<VeyraShell>,
) -> Stateful<Div> {
    veyra_btn_sm(
        id,
        label,
        None,
        if selected {
            BtnTone::Accent
        } else {
            BtnTone::Subtle
        },
        p,
    )
    .on_click(cx.listener(move |s, _, _, cx| {
        s.displays.edit(change);
        cx.notify()
    }))
}
fn line(label: &'static str, controls: Div, p: &VeyraPalette) -> Div {
    h_flex()
        .w_full()
        .gap(px(10.))
        .items_start()
        .py(px(10.))
        .border_b_1()
        .border_color(p.hairline)
        .child(
            div()
                .w(px(134.))
                .pt(px(4.))
                .text_sm()
                .text_color(p.text_secondary)
                .child(label),
        )
        .child(controls.flex_1().min_w_0().flex_wrap().gap(px(6.)))
}
pub fn render(s: &VeyraShell, window: &Window, cx: &mut Context<VeyraShell>) -> Div {
    let d = &s.displays;
    let p = &s.palette;
    let width = f32::from(window.viewport_size().width);
    let area = (width
        - if s.sidebar_collapsed { 52. } else { 224. }
        - if width < 1060. { 44. } else { 72. })
    .clamp(240., 944.);
    let mut header = h_flex().gap(px(8.)).items_center().child(
        div()
            .flex_1()
            .text_size(px(24.))
            .font_weight(FontWeight::SEMIBOLD)
            .child("Displays"),
    );
    if let Some(l) = &d.draft {
        header = header.child(tag(l.backend.name(), p.accent_wash, p.accent))
    }
    if !d.editing() {
        header = header.child(
            veyra_icon_btn(
                "reload-displays",
                IconName::RefreshCw,
                "Detect displays",
                false,
                p,
            )
            .on_click(cx.listener(|s, _, _, cx| s.refresh_displays(cx))),
        );
    } else if !d.busy && d.preview.is_none() && d.drag.is_none() {
        header = header
            .child(option(
                "display-reset",
                "Reset".into(),
                false,
                Edit::Reset,
                p,
                cx,
            ))
            .child(
                veyra_btn(
                    "display-preview",
                    "Test layout",
                    Some(IconName::Play),
                    BtnTone::Accent,
                    p,
                )
                .on_click(cx.listener(|s, _, _, cx| s.test_displays(cx))),
            );
    }
    let mut view = v_flex().w_full().max_w(px(944.)).gap(px(12.)).child(header);
    if d.busy && (d.draft.is_none() || d.original != d.draft) {
        return view.child(loading_rows(
            "Checking display layout…",
            p,
            s.config.general.reduce_motion,
        ));
    }
    if !d.notice.is_empty() {
        view = view.child(
            div()
                .text_sm()
                .text_color(if d.error { p.warning } else { p.success })
                .child(d.notice.clone()),
        );
    }
    let Some(l) = d.draft.as_ref() else {
        return view.child(
            div()
                .text_sm()
                .text_color(p.text_secondary)
                .child("Check your compositor and display tools, then refresh."),
        );
    };
    if d.preview.is_some() {
        return view
            .child(
                h_flex()
                    .items_center()
                    .gap(px(10.))
                    .bg(p.accent_wash)
                    .p(px(14.))
                    .rounded(px(10.))
                    .child(
                        div()
                            .flex_1()
                            .child(format!("Keep these settings? Reverting in {}s", d.seconds)),
                    )
                    .child(
                        veyra_btn("displays-revert", "Revert", None, BtnTone::Subtle, p)
                            .on_click(cx.listener(|s, _, _, cx| s.finish_displays(false, cx))),
                    )
                    .child(
                        veyra_btn(
                            "displays-keep",
                            "Keep layout",
                            Some(IconName::Check),
                            BtnTone::Accent,
                            p,
                        )
                        .on_click(cx.listener(|s, _, _, cx| s.finish_displays(true, cx))),
                    ),
            )
            .child(diagram(s, l, area, cx));
    }
    let session = s
        .distro
        .desktop_shell
        .as_deref()
        .unwrap_or(&s.distro.desktop);
    let hint = format!(
        "{session}   ·   Session only. Your configuration files stay unchanged. Tests revert after {} seconds.",
        displays::TIMEOUT
    );
    view = view
        .child(div().text_sm().text_color(p.text_secondary).child(hint))
        .child(diagram(s, l, area, cx));
    let mut selectors = h_flex().gap(px(7.)).flex_wrap().items_center();
    for (i, o) in l.screens.iter().enumerate() {
        selectors = selectors.child(
            veyra_btn_sm(
                ("choose-monitor", i),
                format!("{}   {}", i + 1, o.name),
                None,
                if i == d.selected {
                    BtnTone::Accent
                } else {
                    BtnTone::Subtle
                },
                p,
            )
            .on_click(cx.listener(move |s, _, _, cx| {
                s.displays.selected = i;
                s.displays.expanded = false;
                cx.notify()
            })),
        );
    }
    if l.screens.len() > 1 && !l.locked() {
        selectors = selectors
            .child(div().flex_1())
            .child(option(
                "align-displays",
                "Side by side".into(),
                false,
                Edit::Align(false),
                p,
                cx,
            ))
            .child(option(
                "stack-displays",
                "Stack vertically".into(),
                false,
                Edit::Align(true),
                p,
                cx,
            ));
    }
    let o = &l.screens[d.selected];
    view = view.child(selectors).child(
        h_flex()
            .justify_between()
            .items_center()
            .child(section_heading(
                if o.model.is_empty() {
                    o.name.clone()
                } else {
                    o.model.clone()
                },
                p,
            ))
            .child(div().text_xs().text_color(p.text_muted).child(format!(
                "{}   ·   {}   ·   X {}    Y {}",
                o.mode.size(),
                o.mode.hz(),
                o.x,
                o.y
            ))),
    );
    if l.locked() {
        return view.child("To preserve the current setup, use your desktop’s display tool for mirrored, flipped, VRR or high bit-depth outputs.");
    }
    let mut resolutions = h_flex();
    let mut rates = h_flex();
    let mut seen = std::collections::HashSet::new();
    for (i, &mode) in o.modes.iter().enumerate() {
        let same = (mode.w, mode.h) == (o.mode.w, o.mode.h);
        if seen.insert((mode.w, mode.h)) && (seen.len() <= 5 || d.expanded || same) {
            resolutions = resolutions.child(option(
                ("resolution", i),
                mode.size(),
                same,
                Edit::Mode(if same { o.mode } else { mode }),
                p,
                cx,
            ))
        }
        if same {
            rates = rates.child(option(
                ("rate", i),
                if mode.mhz == 0 {
                    "Auto".into()
                } else {
                    mode.hz()
                },
                mode == o.mode,
                Edit::Mode(mode),
                p,
                cx,
            ))
        }
    }
    if seen.len() > 5 {
        resolutions = resolutions.child(
            veyra_btn_sm(
                "all-modes",
                if d.expanded { "Less" } else { "More" },
                None,
                BtnTone::Ghost,
                p,
            )
            .on_click(cx.listener(|s, _, _, cx| {
                s.displays.expanded = !s.displays.expanded;
                cx.notify()
            })),
        )
    }
    let mut controls = v_flex()
        .w_full()
        .child(line("Resolution", resolutions, p))
        .child(line("Refresh rate", rates, p));
    if l.backend != Backend::X11 {
        let mut scales = h_flex();
        for (i, scale) in o.scales().into_iter().enumerate() {
            scales = scales.child(option(
                ("scale", i),
                format!("{:.0}%", scale * 100.),
                o.scale == scale,
                Edit::Scale(scale),
                p,
                cx,
            ));
        }
        controls = controls.child(line("Scale", scales, p));
    }
    let mut rotation = h_flex();
    for (idx, name) in ["Normal", "Left 90°", "180°", "Right 90°"]
        .into_iter()
        .enumerate()
    {
        rotation = rotation.child(option(
            ("orientation", idx),
            name.into(),
            o.rotation == idx as u8,
            Edit::Rotate(idx as u8),
            p,
            cx,
        ));
    }
    view.child(controls.child(line("Orientation", rotation, p)))
}
