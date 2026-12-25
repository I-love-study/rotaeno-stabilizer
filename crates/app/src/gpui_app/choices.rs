use super::*;

const LANGUAGES: [(&str, &str); 4] = [
    ("zh-CN", "中文"),
    ("en", "English"),
    ("ja", "日本語"),
    ("ko", "한국어"),
];

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum ChoiceMenu {
    Language,
    Encoding,
    Timing,
    Backend,
    Appearance,
    RotationVersion,
}

impl ChoiceMenu {
    fn labels(self) -> Vec<String> {
        let translated = |keys: &[&str]| keys.iter().map(|key| i18n::tr_simple(key)).collect();
        match self {
            Self::Language => LANGUAGES.map(|(_, label)| label.to_owned()).into(),
            Self::Encoding => translated(&["bitrate-mode", "custom-mode"]),
            Self::Timing => ["CFR", "VFR"].map(str::to_owned).into(),
            Self::Backend => translated(&["legacy", "pipeline", "libplacebo"]),
            Self::Appearance => translated(&["light", "dark", "system"]),
            Self::RotationVersion => [
                "1".to_owned(),
                "2".to_owned(),
                i18n::tr_simple("visual-rotation"),
            ]
            .into(),
        }
    }
}

impl Desktop {
    pub(super) fn choice(
        &self,
        menu: ChoiceMenu,
        enabled: bool,
        colors: Colors,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let (id, selected) = match menu {
            ChoiceMenu::Language => (
                "language",
                LANGUAGES
                    .iter()
                    .position(|(locale, _)| *locale == self.language)
                    .unwrap_or_default(),
            ),
            ChoiceMenu::Encoding => ("encoding-mode", usize::from(!self.simple_mode)),
            ChoiceMenu::Timing => ("timing", usize::from(self.vfr)),
            ChoiceMenu::Backend => (
                "backend",
                match self.backend {
                    Backend::Legacy => 0,
                    Backend::Pipeline => 1,
                    Backend::Libplacebo => 2,
                },
            ),
            ChoiceMenu::Appearance => (
                "appearance",
                match self.theme {
                    ThemeMode::Light => 0,
                    ThemeMode::Dark => 1,
                    ThemeMode::System => 2,
                },
            ),
            ChoiceMenu::RotationVersion => (
                "rotation-version",
                match self.field_value(Field::RotationVersion, cx).as_str() {
                    "1" => 0,
                    "visual" => 2,
                    _ => 1,
                },
            ),
        };
        let labels = menu.labels();
        let count = labels.len();
        let highlighted = self
            .menu
            .filter(|(open, _)| *open == menu)
            .map(|(_, index)| index);
        let label = if menu == ChoiceMenu::Timing && self.backend == Backend::Pipeline {
            i18n::tr_simple("cfr-only")
        } else {
            labels[selected].clone()
        };
        let name = match menu {
            ChoiceMenu::Language => "language",
            ChoiceMenu::Encoding => "encoding-mode",
            ChoiceMenu::Timing => "frame-timing",
            ChoiceMenu::Backend => "implementation",
            ChoiceMenu::Appearance => "appearance",
            ChoiceMenu::RotationVersion => "rotation-version",
        };

        div()
            .id(id)
            .role(gpui::Role::ComboBox)
            .aria_label(i18n::tr_simple(name))
            .aria_value(label.clone())
            .aria_expanded(highlighted.is_some())
            .relative()
            .h(px(32.))
            .min_w(px(0.))
            .flex_shrink_0()
            .when(enabled, |control| {
                control.focusable().tab_stop(true).on_key_down(cx.listener(
                    move |view, event: &gpui::KeyDownEvent, window, cx| {
                        let key = event.keystroke.key.as_str();
                        view.menu = match (key, highlighted) {
                            ("escape", Some(_)) => None,
                            ("tab", Some(_)) => {
                                view.menu = None;
                                if event.keystroke.modifiers.shift {
                                    window.focus_prev(cx);
                                } else {
                                    window.focus_next(cx);
                                }
                                cx.notify();
                                cx.stop_propagation();
                                return;
                            }
                            ("enter" | "space", Some(index)) => {
                                view.choose(menu, index, cx);
                                cx.stop_propagation();
                                return;
                            }
                            ("enter" | "space" | "up" | "down", None) => Some((menu, selected)),
                            ("up", Some(index)) => Some((menu, index.saturating_sub(1))),
                            ("down", Some(index)) => Some((menu, (index + 1).min(count - 1))),
                            _ => return,
                        };
                        cx.notify();
                        cx.stop_propagation();
                    },
                ))
            })
            .child(
                control_surface(colors)
                    .id("trigger")
                    .w_full()
                    .justify_between()
                    .gap_2()
                    .px_2()
                    .when(enabled, |trigger| {
                        trigger
                            .cursor_pointer()
                            .hover(|style| style.bg(rgb(colors.hover)))
                            .on_click(cx.listener(move |view, _, _, cx| {
                                view.menu = highlighted.is_none().then_some((menu, selected));
                                cx.notify();
                            }))
                    })
                    .when(!enabled, |trigger| trigger.opacity(0.55))
                    .child(div().min_w(px(0.)).truncate().child(label))
                    .child(chevron(colors)),
            )
            .when_some(highlighted, |control, highlighted| {
                control.child(dropdown(
                    popup(colors).children(labels.into_iter().enumerate().map(|(index, label)| {
                        menu_item(index, label, colors)
                            .when(index == highlighted, |item| item.bg(rgb(colors.hover)))
                            .on_click(
                                cx.listener(move |view, _, _, cx| view.choose(menu, index, cx)),
                            )
                    })),
                    cx.listener(move |view, _, _, cx| {
                        if view.menu.is_some_and(|(open, _)| open == menu) {
                            view.menu = None;
                            cx.notify();
                        }
                    }),
                ))
            })
    }

    fn choose(&mut self, menu: ChoiceMenu, index: usize, cx: &mut Context<Self>) {
        self.menu = None;
        match menu {
            ChoiceMenu::Language => self.switch_language(LANGUAGES[index].0, cx),
            ChoiceMenu::Encoding => self.simple_mode = index == 0,
            ChoiceMenu::Timing => {
                self.vfr = index == 1;
                if self.vfr {
                    self.set_field(Field::Fps, String::new(), cx);
                }
            }
            ChoiceMenu::Backend => {
                self.backend = [Backend::Legacy, Backend::Pipeline, Backend::Libplacebo][index];
                if self.backend == Backend::Pipeline {
                    self.vfr = false;
                }
            }
            ChoiceMenu::Appearance => {
                self.theme = [ThemeMode::Light, ThemeMode::Dark, ThemeMode::System][index];
            }
            ChoiceMenu::RotationVersion => {
                self.set_field(Field::RotationVersion, ["1", "2", "visual"][index], cx);
            }
        }
        cx.notify();
    }
}
