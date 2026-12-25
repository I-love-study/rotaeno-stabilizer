use super::*;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum ThemeMode {
    System,
    Light,
    Dark,
}

#[derive(Clone, Copy)]
pub(super) struct Colors {
    pub(super) dark: bool,
    pub(super) canvas: u32,
    pub(super) panel: u32,
    pub(super) field: u32,
    pub(super) control_border: u32,
    pub(super) hover: u32,
    pub(super) check_border: u32,
    pub(super) border: u32,
    pub(super) text: u32,
    pub(super) muted: u32,
    pub(super) accent: u32,
}

impl Colors {
    pub(super) fn for_mode(
        mode: ThemeMode,
        accent: Option<u32>,
        appearance: WindowAppearance,
    ) -> Self {
        let light = match mode {
            ThemeMode::Light => true,
            ThemeMode::Dark => false,
            ThemeMode::System => matches!(
                appearance,
                WindowAppearance::Light | WindowAppearance::VibrantLight
            ),
        };
        if light {
            Self {
                dark: false,
                canvas: 0xfafafa,
                panel: 0xf0f0f0,
                field: 0xfafafa,
                control_border: 0xe4e4e4,
                hover: 0xe8e8e8,
                check_border: 0x606060,
                border: 0x848484,
                text: 0x191919,
                muted: 0x606060,
                accent: accent.unwrap_or(0x005fb8),
            }
        } else {
            Self {
                dark: true,
                canvas: 0x1c1c1c,
                panel: 0x2c2c2c,
                field: 0x393939,
                control_border: 0x494949,
                hover: 0x454545,
                check_border: 0xa6a6a6,
                border: 0x3d3d3d,
                text: 0xffffff,
                muted: 0xc5c5c5,
                accent: accent.unwrap_or(0x60cdff),
            }
        }
    }
}
impl Desktop {
    fn set_accent_channel(&mut self, shift: u32, value: u32, cx: &mut Context<Self>) {
        self.accent = (self.accent & !(0xff << shift)) | (value << shift);
        self.system_accent = false;
        cx.notify();
    }
    pub(super) fn render_theme_dialog(&self, colors: Colors, cx: &mut Context<Self>) -> Div {
        let presets = [
            ("accent-blue", 0x0078d4),
            ("accent-purple", 0x8b5cf6),
            ("accent-pink", 0xdb2777),
            ("accent-red", 0xdc2626),
            ("accent-orange", 0xd97706),
            ("accent-green", 0x059669),
        ];
        modal().child(
            panel(colors)
                .w(px(420.))
                .p_5()
                .gap_2()
                .on_mouse_down_out(cx.listener(|view, _, _, cx| {
                    if view.menu.is_none() {
                        view.show_theme = false;
                        cx.notify();
                    }
                }))
                .child(heading("theme-settings", 18.))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_3()
                        .child(div().w(px(100.)).child(i18n::tr_simple("appearance")))
                        .child(
                            self.choice(ChoiceMenu::Appearance, true, colors, cx)
                                .flex_1(),
                        ),
                )
                .child(
                    checkbox(
                        &i18n::tr_simple("system-accent"),
                        self.system_accent,
                        true,
                        colors,
                    )
                    .on_click(cx.listener(|view, _, _, cx| {
                        view.system_accent = !view.system_accent;
                        cx.notify();
                    })),
                )
                .child(
                    div()
                        .flex()
                        .gap_2()
                        .children(presets.into_iter().map(|(label, color)| {
                            let name = i18n::tr_simple(label);
                            div()
                                .id(label)
                                .flex_1()
                                .h(px(28.))
                                .rounded(px(4.))
                                .bg(rgb(color))
                                .cursor_pointer()
                                .hover(|style| style.opacity(0.85))
                                .when(!self.system_accent && self.accent == color, |swatch| {
                                    swatch.border_2().border_color(rgb(colors.text))
                                })
                                .tooltip(move |_, cx| {
                                    cx.new(|_| TextTooltip(name.clone(), colors)).into()
                                })
                                .on_click(cx.listener(move |view, _, _, cx| {
                                    view.accent = color;
                                    view.system_accent = false;
                                    cx.notify();
                                }))
                        })),
                )
                .children(
                    [("R", 16), ("G", 8), ("B", 0)]
                        .map(|(label, shift)| self.accent_channel_row(label, shift, colors, cx)),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_3()
                        .child(
                            div()
                                .flex_1()
                                .h(px(32.))
                                .rounded(px(4.))
                                .bg(rgb(colors.accent)),
                        )
                        .child(
                            button("close-theme", &i18n::tr_simple("close"), true, colors)
                                .w(px(100.))
                                .on_click(cx.listener(|view, _, _, cx| {
                                    view.menu = None;
                                    view.show_theme = false;
                                    cx.notify();
                                })),
                        ),
                ),
        )
    }

    fn accent_channel_row(
        &self,
        label: &'static str,
        shift: u32,
        colors: Colors,
        cx: &mut Context<Self>,
    ) -> Div {
        let value = (colors.accent >> shift) & 0xff;
        let fraction = relative(value as f32 / 255.);
        let bounds = std::rc::Rc::new(Cell::new(Bounds::<Pixels>::default()));
        let track_bounds = bounds.clone();
        let down_bounds = bounds.clone();

        div()
            .flex()
            .items_center()
            .gap_3()
            .child(div().w(px(24.)).child(label))
            .child(
                div()
                    .on_children_prepainted(move |children, _, _| track_bounds.set(children[0]))
                    .id(label)
                    .role(gpui::Role::Slider)
                    .aria_label(label)
                    .aria_numeric_value(f64::from(value))
                    .aria_min_numeric_value(0.)
                    .aria_max_numeric_value(255.)
                    .aria_numeric_value_step(1.)
                    .relative()
                    .h(px(20.))
                    .flex_1()
                    .child(
                        div()
                            .absolute()
                            .left(px(8.))
                            .right(px(8.))
                            .top(px(9.))
                            .h(px(2.))
                            .rounded_full()
                            .bg(rgb(colors.check_border))
                            .child(
                                div()
                                    .w(fraction)
                                    .h_full()
                                    .rounded_full()
                                    .bg(rgb(colors.accent)),
                            )
                            .child(
                                div()
                                    .absolute()
                                    .left(fraction)
                                    .top(px(-7.))
                                    .ml(px(-8.))
                                    .size(px(16.))
                                    .rounded_full()
                                    .border_2()
                                    .border_color(rgb(colors.field))
                                    .bg(rgb(colors.accent)),
                            ),
                    )
                    .when(self.system_accent, |slider| slider.opacity(0.5))
                    .when(!self.system_accent, |slider| {
                        slider
                            .cursor_pointer()
                            .focusable()
                            .tab_stop(true)
                            .on_key_down(cx.listener(
                                move |view, event: &gpui::KeyDownEvent, _, cx| {
                                    let next = match event.keystroke.key.as_str() {
                                        "left" | "down" => value.saturating_sub(1),
                                        "right" | "up" => (value + 1).min(255),
                                        "home" => 0,
                                        "end" => 255,
                                        _ => return,
                                    };
                                    view.set_accent_channel(shift, next, cx);
                                    cx.stop_propagation();
                                },
                            ))
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(move |view, event: &MouseDownEvent, _, cx| {
                                    view.dragging_accent = Some(shift);
                                    view.set_accent_channel(
                                        shift,
                                        slider_value(down_bounds.get(), event.position.x),
                                        cx,
                                    );
                                }),
                            )
                            .on_mouse_move(cx.listener(
                                move |view, event: &MouseMoveEvent, _, cx| {
                                    if view.dragging_accent == Some(shift)
                                        && event.pressed_button == Some(MouseButton::Left)
                                    {
                                        view.set_accent_channel(
                                            shift,
                                            slider_value(bounds.get(), event.position.x),
                                            cx,
                                        );
                                    }
                                },
                            ))
                            .on_mouse_up(
                                MouseButton::Left,
                                cx.listener(|view, _, _, _| view.dragging_accent = None),
                            )
                            .on_mouse_up_out(
                                MouseButton::Left,
                                cx.listener(|view, _, _, _| view.dragging_accent = None),
                            )
                    }),
            )
            .child(div().w(px(32.)).text_right().child(value.to_string()))
    }
}
fn slider_value(bounds: Bounds<Pixels>, x: Pixels) -> u32 {
    (((x - bounds.left()) / bounds.size.width).clamp(0., 1.) * 255.).round() as u32
}

#[cfg(windows)]
pub(super) struct SystemColors {
    settings: windows::UI::ViewManagement::UISettings,
    token: Option<i64>,
    light: Option<u32>,
    dark: Option<u32>,
}

#[cfg(windows)]
impl SystemColors {
    pub(super) fn observe(cx: &mut Context<Desktop>) -> Option<Self> {
        use futures::{StreamExt, channel::mpsc};
        use windows::{Foundation::TypedEventHandler, UI::ViewManagement::UISettings};
        let settings = UISettings::new().ok()?;
        let (tx, mut updates) = mpsc::unbounded();
        let token = settings
            .ColorValuesChanged(&TypedEventHandler::new(move |_, _| {
                let _ = tx.unbounded_send(());
                Ok(())
            }))
            .ok();
        // WinRT can notify on a worker thread. Read the palette on GPUI's UI thread.
        cx.spawn(async move |view, cx| {
            while updates.next().await.is_some() {
                if view
                    .update(cx, |view, cx| {
                        if let Some(system) = &mut view.system_colors {
                            system.refresh();
                        }
                        if view.system_accent {
                            cx.notify();
                        }
                    })
                    .is_err()
                {
                    break;
                }
            }
        })
        .detach();
        let mut colors = Self {
            settings,
            token,
            light: None,
            dark: None,
        };
        colors.refresh();
        Some(colors)
    }

    fn refresh(&mut self) {
        use windows::UI::ViewManagement::UIColorType;
        let read = |kind| {
            self.settings
                .GetColorValue(kind)
                .ok()
                .map(|c| u32::from_be_bytes([0, c.R, c.G, c.B]))
        };
        self.light = read(UIColorType::AccentDark1);
        self.dark = read(UIColorType::AccentLight2);
    }

    pub(super) fn accent(&self, dark: bool) -> Option<u32> {
        if dark { self.dark } else { self.light }
    }
}

#[cfg(windows)]
impl Drop for SystemColors {
    fn drop(&mut self) {
        if let Some(token) = self.token {
            let _ = self.settings.RemoveColorValuesChanged(token);
        }
    }
}
