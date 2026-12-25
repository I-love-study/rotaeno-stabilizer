use super::*;

#[derive(Clone)]
pub(super) struct HardwareRow {
    codec: String,
    kind: String,
    note: String,
}
impl Desktop {
    pub(super) fn verify_codec(&mut self, codec: String, is_encoder: bool, cx: &mut Context<Self>) {
        if codec.trim().is_empty() {
            return;
        }
        let expected = codec.clone();
        let executor = cx.background_executor().clone();
        cx.spawn(async move |view, cx| {
            let test_codec = codec.clone();
            let ok = executor
                .spawn(async move {
                    if is_encoder {
                        ffmpeg::encoder_works(test_codec.trim())
                    } else {
                        ffmpeg::decoder_works_with_sample(test_codec.trim())
                    }
                })
                .await;
            let _ = view.update(cx, |view, cx| {
                let current = view.field_value(
                    if is_encoder {
                        Field::Encoder
                    } else {
                        Field::Decoder
                    },
                    cx,
                );
                if current.trim() == expected.trim() {
                    if is_encoder {
                        view.encoder_status = Some(ok);
                    } else {
                        view.decoder_status = Some(ok);
                    }
                    cx.notify();
                }
            });
        })
        .detach();
    }

    fn test_hardware(&mut self, _: &gpui::ClickEvent, _: &mut Window, cx: &mut Context<Self>) {
        let codec = self.field_value(Field::HwCodec, cx);
        if codec.trim().is_empty() {
            self.hw_status = i18n::tr_simple("hw-test-empty");
            cx.notify();
            return;
        }
        self.hw_rows.clear();
        self.hw_status = i18n::tr("hw-testing", &[("codec", &codec)]);
        self.hw_request_id = self.hw_request_id.wrapping_add(1);
        let request_id = self.hw_request_id;
        cx.notify();
        let request = codec.clone();
        let executor = cx.background_executor().clone();
        cx.spawn(async move |view, cx| {
            let outcome = executor
                .spawn(async move {
                    match ffmpeg::test_hardware_acceleration(&request) {
                        Ok(result) => {
                            let mut rows = Vec::new();
                            for encoder in &result.encoders {
                                rows.push(hardware_row(encoder, true));
                            }
                            for decoder in &result.decoders {
                                rows.push(hardware_row(decoder, false));
                            }
                            Ok(rows)
                        }
                        Err(error) => Err(error.to_string()),
                    }
                })
                .await;
            let _ = view.update(cx, |view, cx| {
                if view.hw_request_id != request_id
                    || view.field_value(Field::HwCodec, cx).trim() != codec.trim()
                {
                    return;
                }
                match outcome {
                    Ok(rows) if rows.is_empty() => {
                        view.hw_status = i18n::tr("hw-none", &[("codec", &codec)]);
                        view.hw_rows.clear();
                    }
                    Ok(rows) => {
                        view.hw_rows = rows;
                        view.hw_status.clear();
                    }
                    Err(error) => {
                        let message = i18n::tr("hw-error", &[("error", &error)]);
                        view.hw_status = message.clone();
                        view.error_message = Some(message);
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(super) fn render_hardware(
        &self,
        colors: Colors,
        editable: bool,
        cx: &mut Context<Self>,
    ) -> Div {
        panel(colors)
            .flex_grow_1()
            .flex_basis(px(258.))
            .min_w(px(0.))
            .gap(px(6.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .child(div().text_size(px(13.)).child(i18n::tr_simple("codec")))
                    .child(div().w(px(80.)).flex_shrink_0().child(entry_box(
                        self.fields[&Field::HwCodec].clone(),
                        colors,
                        editable,
                    )))
                    .child(
                        button("hw-test", &i18n::tr_simple("select"), editable, colors)
                            .flex_1()
                            .when(editable, |button| {
                                button.on_click(cx.listener(Self::test_hardware))
                            }),
                    ),
            )
            .child(
                div()
                    .text_size(px(11.))
                    .line_height(px(12.))
                    .text_color(rgb(colors.accent))
                    .child(self.hw_status.clone()),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_h(px(0.))
                    .overflow_hidden()
                    .rounded(px(4.))
                    .border_1()
                    .border_color(rgb(colors.border))
                    .bg(rgb(colors.canvas))
                    .child(
                        table_row(i18n::tr_simple("codec"), i18n::tr_simple("type"))
                            .font_weight(gpui::FontWeight::BOLD),
                    )
                    .child(separator(colors.border))
                    .child(
                        div()
                            .id("hardware-rows")
                            .flex_1()
                            .min_h(px(0.))
                            .overflow_y_scroll()
                            .children(self.hw_rows.iter().enumerate().map(|(index, row)| {
                                let note = row.note.clone();
                                table_row(row.codec.clone(), row.kind.clone())
                                    .id(index)
                                    .when(index % 2 == 1, |row| row.bg(rgb(colors.panel)))
                                    .tooltip(move |_, cx| {
                                        cx.new(|_| TextTooltip(note.clone(), colors)).into()
                                    })
                            })),
                    ),
            )
    }
}
fn hardware_row(codec: &str, is_encoder: bool) -> HardwareRow {
    let (vendor, format, kind) = ffmpeg::codec_note_keys(codec, is_encoder);
    HardwareRow {
        codec: codec.into(),
        kind: i18n::tr_simple(if is_encoder { "encoder" } else { "decoder" }),
        note: i18n::tr(
            "codec-note",
            &[
                ("vendor", &i18n::tr_simple(vendor)),
                ("format", &i18n::tr_simple(format)),
                ("kind", &i18n::tr_simple(kind)),
            ],
        ),
    }
}
