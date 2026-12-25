use super::*;

impl Desktop {
    pub(super) fn render_about_dialog(&self, colors: Colors, cx: &mut Context<Self>) -> Div {
        modal().child(
            panel(colors)
                .w(px(400.))
                .p_6()
                .gap_6()
                .on_mouse_down_out(cx.listener(|view, _, _, cx| {
                    view.show_about = false;
                    cx.notify();
                }))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_4()
                        .child(img(app_icon()).size(px(48.)))
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap_1()
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap_2()
                                        .child(img(wordmark(colors.dark)).w(px(120.)).h(px(39.)))
                                        .child(
                                            div()
                                                .text_size(px(22.))
                                                .font_weight(gpui::FontWeight::BOLD)
                                                .child("Stabilizer"),
                                        ),
                                )
                                .child(
                                    div()
                                        .text_size(px(13.))
                                        .text_color(rgb(colors.muted))
                                        .child(i18n::tr_simple("author")),
                                ),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .justify_between()
                        .child(
                            button(
                                "project-home",
                                &i18n::tr_simple("project-homepage"),
                                true,
                                colors,
                            )
                            .on_click(cx.listener(|_, _, _, cx| cx.open_url(PROJECT_URL))),
                        )
                        .child(
                            button("close-about", &i18n::tr_simple("close"), true, colors)
                                .w(px(80.))
                                .on_click(cx.listener(|view, _, _, cx| {
                                    view.show_about = false;
                                    cx.notify();
                                })),
                        ),
                ),
        )
    }

    pub(super) fn render_error_dialog(
        &self,
        colors: Colors,
        message: String,
        cx: &mut Context<Self>,
    ) -> Div {
        modal().child(
            panel(colors)
                .w(px(460.))
                .h(px(210.))
                .p(px(18.))
                .gap_3()
                .child(heading("error-title", 17.))
                .child(
                    div()
                        .id("error-body")
                        .flex_1()
                        .min_h(px(0.))
                        .overflow_y_scroll()
                        .child(message),
                )
                .child(
                    button("dismiss-error", &i18n::tr_simple("ok"), true, colors)
                        .w(px(100.))
                        .mx_auto()
                        .on_click(cx.listener(|view, _, _, cx| {
                            view.error_message = None;
                            cx.notify();
                        })),
                ),
        )
    }
}
