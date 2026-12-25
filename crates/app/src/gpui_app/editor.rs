use super::*;

impl Desktop {
    pub(super) fn pick_input(
        &mut self,
        _: &gpui::ClickEvent,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.pick_file(Field::Input, cx);
    }

    pub(super) fn pick_cover(
        &mut self,
        _: &gpui::ClickEvent,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.pick_file(Field::Cover, cx);
    }

    fn pick_file(&mut self, field: Field, cx: &mut Context<Self>) {
        if self.is_running() || self.picking {
            return;
        }
        self.picking = true;
        cx.notify();
        let picker = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some(if field == Field::Cover {
                i18n::tr_simple("pick-cover").into()
            } else {
                i18n::tr_simple("pick-input").into()
            }),
        });
        cx.spawn(async move |view, cx| {
            let selection = picker
                .await
                .map_err(anyhow::Error::from)
                .and_then(|result| result);
            let _ = view.update(cx, |view, cx| {
                view.picking = false;
                match selection {
                    Ok(Some(paths)) => {
                        if let Some(path) = paths.into_iter().next() {
                            if field == Field::Input {
                                view.set_field(
                                    Field::Input,
                                    path.to_string_lossy().into_owned(),
                                    cx,
                                );
                                view.set_field(
                                    Field::Output,
                                    default_video_output(&path).to_string_lossy().into_owned(),
                                    cx,
                                );
                                view.set_field(
                                    Field::Mask,
                                    default_sibling_path(&path, "_mask.mp4")
                                        .to_string_lossy()
                                        .into_owned(),
                                    cx,
                                );
                                view.set_field(
                                    Field::Cmd,
                                    default_sibling_path(&path, "_rotate.cmd")
                                        .to_string_lossy()
                                        .into_owned(),
                                    cx,
                                );
                            } else {
                                view.set_field(field, path.to_string_lossy().into_owned(), cx);
                            }
                        }
                    }
                    Ok(None) => {}
                    Err(error) => {
                        view.error_message =
                            Some(format!("{}: {error}", i18n::tr_simple("picker-error")))
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(super) fn pick_output(&mut self, field: Field, cx: &mut Context<Self>) {
        if self.is_running() || self.picking {
            return;
        }
        self.picking = true;
        let current = self.field_value(field, cx);
        let destination = PathBuf::from(if current.is_empty() {
            "output.mp4"
        } else {
            &current
        });
        let directory = destination
            .parent()
            .filter(|path| !path.as_os_str().is_empty())
            .unwrap_or(Path::new("."));
        let picker = cx.prompt_for_new_path(
            directory,
            destination.file_name().and_then(|name| name.to_str()),
        );
        cx.notify();
        cx.spawn(async move |view, cx| {
            let selection = picker
                .await
                .map_err(anyhow::Error::from)
                .and_then(|result| result);
            let _ = view.update(cx, |view, cx| {
                view.picking = false;
                match selection {
                    Ok(Some(path)) => {
                        view.set_field(field, path.to_string_lossy().into_owned(), cx);
                    }
                    Ok(None) => {}
                    Err(error) => {
                        view.error_message =
                            Some(format!("{}: {error}", i18n::tr_simple("picker-error")))
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(super) fn start(&mut self, _: &gpui::ClickEvent, _: &mut Window, cx: &mut Context<Self>) {
        if self.is_running() || self.picking {
            return;
        }
        let input = self.field_value(Field::Input, cx);
        if input.trim().is_empty() {
            self.error_message = Some(i18n::tr_simple("video-not-found"));
            cx.notify();
            return;
        }
        let parsed = (|| -> Result<_> {
            let vfr = self.backend != Backend::Pipeline && self.vfr;
            let fps_text = self.field_value(Field::Fps, cx);
            let fps = (!vfr && !fps_text.trim().is_empty())
                .then(|| fps_text.parse::<f64>())
                .transpose()
                .context("Invalid FPS")?;
            let height_text = self.field_value(Field::Height, cx);
            let height = (!height_text.trim().is_empty())
                .then(|| height_text.parse::<i32>())
                .transpose()
                .context("Invalid output height")?;
            let rotation_version = self
                .field_value(Field::RotationVersion, cx)
                .parse::<rotaeno_stabilizer_core::RotationVersion>()
                .context("Invalid rotation version")?;
            Ok((
                rotaeno_stabilizer_core::FrameRate::resolve(fps, vfr)?,
                height,
                rotation_version,
            ))
        })();
        let (frame_rate, height, rotation_version) = match parsed {
            Ok(values) => values,
            Err(error) => {
                self.error_message = Some(format!("{error:#}"));
                cx.notify();
                return;
            }
        };
        let optional = |field| {
            let value = self.field_value(field, cx);
            (!value.trim().is_empty()).then_some(value)
        };
        let output = |enabled: bool, field: Field| {
            enabled
                .then(|| optional(field))
                .flatten()
                .map(PathBuf::from)
        };
        let options = ProcessingOptions {
            input: PathBuf::from(input),
            output: output(self.need_video, Field::Output),
            mask: output(self.need_mask, Field::Mask),
            cmd: output(self.need_cmd, Field::Cmd),
            cover: optional(Field::Cover).map(PathBuf::from),
            rotation_version,
            force: self.force,
            backend: self.backend,
            rotation_filter: self.defaults.rotation_filter,
            vulkan_device: self.defaults.vulkan_device.clone(),
            frame_rate,
            encoder: optional(Field::Encoder),
            decoder: optional(Field::Decoder),
            bitrate: optional(Field::Bitrate).filter(|_| self.simple_mode),
            extra_params: optional(Field::ExtraParams).filter(|_| !self.simple_mode),
            height,
            auto_crop: self.auto_crop,
            circle_crop: self.circle_crop,
            display_all: self.display_all,
        };
        self.launch_job(options, cx);
    }

    pub(super) fn render_header(
        &self,
        colors: Colors,
        editable: bool,
        cx: &mut Context<Self>,
    ) -> Div {
        panel(colors)
            .h(px(56.))
            .flex_shrink_0()
            .flex_row()
            .items_center()
            .gap_3()
            .child(
                button("about", &i18n::tr_simple("about-project"), true, colors).on_click(
                    cx.listener(|view, _, _, cx| {
                        view.menu = None;
                        view.show_about = true;
                        cx.notify();
                    }),
                ),
            )
            .child(
                self.choice(ChoiceMenu::Language, true, colors, cx)
                    .w(px(110.)),
            )
            .child(
                button("theme", &i18n::tr_simple("theme"), true, colors).on_click(cx.listener(
                    |view, _, _, cx| {
                        view.menu = None;
                        view.show_theme = true;
                        cx.notify();
                    },
                )),
            )
            .child(div().flex_1())
            .child(div().child(i18n::tr_simple("encoding-mode")))
            .child(
                self.choice(ChoiceMenu::Encoding, editable, colors, cx)
                    .w(px(140.)),
            )
    }

    fn codec_row(
        &self,
        field: Field,
        colors: Colors,
        editable: bool,
        cx: &mut Context<Self>,
    ) -> Div {
        let is_encoder = field == Field::Encoder;
        let (label, status, suggestions) = if is_encoder {
            ("encoder", self.encoder_status, &self.encoder_suggestions)
        } else {
            ("decoder", self.decoder_status, &self.decoder_suggestions)
        };
        let entry = self.fields[&field].clone();
        form_row(&i18n::tr_simple(label), colors)
            .relative()
            .when_some(status, |row, ok| {
                let codec = entry.read(cx).value();
                let message = i18n::tr(
                    if ok { "codec-ok" } else { "codec-fail" },
                    &[("codec", codec.trim())],
                );
                let color = if ok {
                    colors.accent
                } else if colors.dark {
                    0xff9c94
                } else {
                    0xb42318
                };
                row.child(
                    div()
                        .id(("codec-status", entry.entity_id()))
                        .absolute()
                        .left(px(88.))
                        .top_0()
                        .bottom_0()
                        .w(px(24.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .text_size(px(12.))
                        .text_color(rgb(color))
                        .child(if ok { "✓" } else { "✗" })
                        .tooltip(move |_, cx| {
                            cx.new(|_| TextTooltip(message.clone(), colors)).into()
                        }),
                )
            })
            .child(
                div()
                    .id(label)
                    .relative()
                    .flex_1()
                    .min_w(px(0.))
                    .child(entry_box(entry, colors, editable))
                    .when(editable && !suggestions.is_empty(), |control| {
                        control.child(dropdown(
                            popup(colors).children(suggestions.iter().enumerate().map(
                                |(index, choice)| {
                                    let choice = choice.clone();
                                    menu_item(index, choice.clone(), colors).on_click(cx.listener(
                                        move |view, _, _, cx| {
                                            view.set_field(field, choice.clone(), cx);
                                            if is_encoder {
                                                view.encoder_suggestions.clear();
                                            } else {
                                                view.decoder_suggestions.clear();
                                            }
                                            view.verify_codec(choice.clone(), is_encoder, cx);
                                            cx.notify();
                                        },
                                    ))
                                },
                            )),
                            cx.listener(move |view, _, _, cx| {
                                if is_encoder {
                                    view.encoder_suggestions.clear();
                                } else {
                                    view.decoder_suggestions.clear();
                                }
                                cx.notify();
                            }),
                        ))
                    }),
            )
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn render_editor(
        &self,
        colors: Colors,
        editable: bool,
        input_picker: Stateful<Div>,
        cover_picker: Stateful<Div>,
        output_picker: Stateful<Div>,
        mask_picker: Stateful<Div>,
        cmd_picker: Stateful<Div>,
        start_button: Stateful<Div>,
        cx: &mut Context<Self>,
    ) -> Div {
        let (encoding_label, encoding_field) = if self.simple_mode {
            ("bitrate", Field::Bitrate)
        } else {
            ("extra-args", Field::ExtraParams)
        };
        let input = |label: &str, field| {
            form_row(&i18n::tr_simple(label), colors).child(entry_box(
                self.fields[&field].clone(),
                colors,
                editable,
            ))
        };

        div()
            .flex()
            .flex_row()
            .gap_3()
            .flex_1()
            .min_h(px(0.))
            .child(
                panel(colors).w(px(254.)).flex_shrink_0().p_0().child(
                    div()
                        .id("codec-settings")
                        .flex_1()
                        .min_h(px(0.))
                        .overflow_y_scroll()
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap_2()
                                .p(px(11.))
                                .child(
                                    img(wordmark(colors.dark))
                                        .w(px(230.))
                                        .h(px(74.))
                                        .mx_auto()
                                        .mb(px(4.)),
                                )
                                .child(self.codec_row(Field::Encoder, colors, editable, cx))
                                .child(self.codec_row(Field::Decoder, colors, editable, cx))
                                .child(input(encoding_label, encoding_field))
                                .child(
                                    form_row(&i18n::tr_simple("frame-timing"), colors).child(
                                        self.choice(
                                            ChoiceMenu::Timing,
                                            editable && self.backend != Backend::Pipeline,
                                            colors,
                                            cx,
                                        )
                                        .flex_1(),
                                    ),
                                )
                                .when(!self.vfr, |panel| panel.child(input("fps", Field::Fps)))
                                .child(input("output-height", Field::Height))
                                .child(
                                    form_row(&i18n::tr_simple("rotation-version"), colors).child(
                                        self.choice(
                                            ChoiceMenu::RotationVersion,
                                            editable,
                                            colors,
                                            cx,
                                        )
                                        .flex_1(),
                                    ),
                                ),
                        ),
                ),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_grow_1()
                    .flex_basis(px(448.))
                    .min_w(px(0.))
                    .gap_2()
                    .child(
                        panel(colors)
                            .flex_1()
                            .gap_2()
                            .child(path_row(
                                &i18n::tr_simple("input-video"),
                                self.fields[&Field::Input].clone(),
                                input_picker,
                                colors,
                                editable,
                            ))
                            .child(path_row(
                                &i18n::tr_simple("cover-image"),
                                self.fields[&Field::Cover].clone(),
                                cover_picker,
                                colors,
                                editable,
                            ))
                            .child(separator(colors.accent))
                            .child(output_row(
                                &i18n::tr_simple("output-video"),
                                self.need_video,
                                self.fields[&Field::Output].clone(),
                                output_picker,
                                colors,
                                editable,
                                cx.listener(|view, _, _, cx| {
                                    view.need_video = !view.need_video;
                                    cx.notify();
                                }),
                            ))
                            .child(output_row(
                                &i18n::tr_simple("mask-video"),
                                self.need_mask,
                                self.fields[&Field::Mask].clone(),
                                mask_picker,
                                colors,
                                editable,
                                cx.listener(|view, _, _, cx| {
                                    view.need_mask = !view.need_mask;
                                    cx.notify();
                                }),
                            ))
                            .child(output_row(
                                &i18n::tr_simple("rotation-data"),
                                self.need_cmd,
                                self.fields[&Field::Cmd].clone(),
                                cmd_picker,
                                colors,
                                editable,
                                cx.listener(|view, _, _, cx| {
                                    view.need_cmd = !view.need_cmd;
                                    cx.notify();
                                }),
                            ))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .justify_end()
                                    .gap_6()
                                    .child(
                                        checkbox(
                                            &i18n::tr_simple("force-overwrite"),
                                            self.force,
                                            editable,
                                            colors,
                                        )
                                        .when(
                                            editable,
                                            |item| {
                                                item.on_click(cx.listener(|view, _, _, cx| {
                                                    view.force = !view.force;
                                                    cx.notify();
                                                }))
                                            },
                                        ),
                                    )
                                    .child(start_button),
                            )
                            .child(separator(colors.border))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .child(
                                        div()
                                            .w(px(140.))
                                            .flex_shrink_0()
                                            .child(i18n::tr_simple("implementation")),
                                    )
                                    .child(
                                        self.choice(ChoiceMenu::Backend, editable, colors, cx)
                                            .flex_1(),
                                    ),
                            ),
                    )
                    .child(
                        panel(colors)
                            .h(px(42.))
                            .py_0()
                            .flex_shrink_0()
                            .flex_row()
                            .items_center()
                            .justify_center()
                            .gap_4()
                            .child(
                                checkbox(
                                    &i18n::tr_simple("auto-crop"),
                                    self.auto_crop,
                                    editable,
                                    colors,
                                )
                                .when(editable, |item| {
                                    item.on_click(cx.listener(|view, _, _, cx| {
                                        view.auto_crop = !view.auto_crop;
                                        cx.notify();
                                    }))
                                }),
                            )
                            .child(
                                checkbox(
                                    &i18n::tr_simple("circle-crop"),
                                    self.circle_crop,
                                    editable,
                                    colors,
                                )
                                .when(editable, |item| {
                                    item.on_click(cx.listener(|view, _, _, cx| {
                                        view.circle_crop = !view.circle_crop;
                                        cx.notify();
                                    }))
                                }),
                            )
                            .child(
                                checkbox(
                                    &i18n::tr_simple("display-all"),
                                    self.display_all,
                                    editable,
                                    colors,
                                )
                                .when(editable, |item| {
                                    item.on_click(cx.listener(|view, _, _, cx| {
                                        view.display_all = !view.display_all;
                                        cx.notify();
                                    }))
                                }),
                            ),
                    ),
            )
            .child(self.render_hardware(colors, editable, cx))
    }
}
