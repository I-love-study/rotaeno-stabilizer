use std::cell::Cell;
use std::collections::HashMap;
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::{Arc, OnceLock};
use std::time::Duration;

use anyhow::{Context as _, Result};
use gpui::{
    Animation, AnimationExt, App, Bounds, ClipboardItem, Context, Div, Element,
    ElementInputHandler, Entity, EntityInputHandler, EventEmitter, FocusHandle, Focusable,
    GlobalElementId, Image, ImageFormat, InspectorElementId, KeyBinding, LayoutId, MouseButton,
    MouseDownEvent, MouseMoveEvent, MouseUpEvent, PaintQuad, PathPromptOptions, Pixels, Point,
    ShapedLine, SharedString, SpringAnimation, SpringConfig, Stateful, Style, TextAlign, TextRun,
    TitlebarOptions, UTF16Selection, UnderlineStyle, Window, WindowAppearance, WindowBounds,
    WindowOptions, actions, canvas, div, fill, img, prelude::*, px, relative, rgb, rgba, size,
};
use gpui_platform::application;
use rotaeno_stabilizer_core::{
    Backend, ProcessingOptions, ProcessingProgress, ProcessingReport, ProcessingStage,
    ProgressTracker, ffmpeg,
};

use crate::{Config, default_video_output, i18n};

const SUGGESTION_LIMIT: usize = 8;
const PROJECT_URL: &str = "https://github.com/I-love-study/rotaeno-stabilizer";

actions!(
    text_entry,
    [
        Backspace,
        Delete,
        Left,
        Right,
        SelectLeft,
        SelectRight,
        SelectAll,
        Home,
        End,
        Paste,
        Copy,
        Cut,
        Accept,
    ]
);

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
enum Field {
    Input,
    Cover,
    Output,
    Mask,
    Cmd,
    Encoder,
    Decoder,
    Bitrate,
    ExtraParams,
    Fps,
    Height,
    RotationVersion,
    HwCodec,
}

mod choices;
mod controls;
mod dialogs;
mod editor;
mod hardware;
mod text_entry;
mod theme;
use choices::ChoiceMenu;
use controls::*;
use hardware::HardwareRow;
use text_entry::{FieldEvent, FieldEventKind, TextEntry};
use theme::{Colors, ThemeMode};

mod fonts;
mod job;
mod window_size;
use job::{JobProgress, JobStatus};

struct Desktop {
    defaults: ProcessingOptions,
    fields: HashMap<Field, Entity<TextEntry>>,
    entry_colors: Rc<Cell<Colors>>,
    need_video: bool,
    need_mask: bool,
    need_cmd: bool,
    force: bool,
    auto_crop: bool,
    circle_crop: bool,
    display_all: bool,
    simple_mode: bool,
    backend: Backend,
    vfr: bool,
    language: String,
    fonts: fonts::Fonts,
    theme: ThemeMode,
    system_accent: bool,
    #[cfg(windows)]
    system_colors: Option<theme::SystemColors>,
    accent: u32,
    picking: bool,
    job: Option<JobProgress>,
    layout: window_size::TaskWindow,
    log_text: String,
    error_message: Option<String>,
    show_about: bool,
    show_theme: bool,
    menu: Option<(ChoiceMenu, usize)>,
    dragging_accent: Option<u32>,
    encoder_suggestions: Vec<String>,
    decoder_suggestions: Vec<String>,
    encoder_status: Option<bool>,
    decoder_status: Option<bool>,
    hw_status: String,
    hw_rows: Vec<HardwareRow>,
    hw_request_id: u64,
}

impl Desktop {
    fn new(
        mut defaults: ProcessingOptions,
        config: Config,
        show_warning: bool,
        cx: &mut Context<Self>,
    ) -> Self {
        let has_input = !defaults.input.as_os_str().is_empty();
        let need_video = defaults.output.is_some() || config.video.video_output;
        let need_mask = defaults.mask.is_some() || config.video.mask_output;
        let need_cmd = defaults.cmd.is_some() || config.video.cmd_output;
        if has_input {
            if need_video {
                defaults
                    .output
                    .get_or_insert_with(|| default_video_output(&defaults.input));
            }
            if need_mask {
                defaults
                    .mask
                    .get_or_insert_with(|| default_sibling_path(&defaults.input, "_mask.mp4"));
            }
            if need_cmd {
                defaults
                    .cmd
                    .get_or_insert_with(|| default_sibling_path(&defaults.input, "_rotate.cmd"));
            }
        }
        let vfr = defaults.frame_rate.is_vfr() && defaults.backend != Backend::Pipeline;

        let entry_colors = Rc::new(Cell::new(Colors::for_mode(
            ThemeMode::System,
            None,
            WindowAppearance::Dark,
        )));
        let mut fields = HashMap::new();
        let mut insert = |field, value: String, placeholder: &str| {
            let entry = cx.new(|cx| {
                TextEntry::new(
                    field,
                    &value,
                    placeholder,
                    cx.focus_handle(),
                    Rc::clone(&entry_colors),
                )
            });
            let subscription = cx.subscribe(&entry, move |view, _, event: &FieldEvent, cx| {
                view.field_event(event.clone(), cx);
            });
            subscription.detach();
            fields.insert(field, entry);
        };
        insert(
            Field::Input,
            defaults.input.to_string_lossy().into_owned(),
            "",
        );
        insert(Field::Cover, path_string(defaults.cover.as_deref()), "");
        insert(Field::Output, path_string(defaults.output.as_deref()), "");
        insert(Field::Mask, path_string(defaults.mask.as_deref()), "");
        insert(Field::Cmd, path_string(defaults.cmd.as_deref()), "");
        insert(
            Field::Encoder,
            defaults.encoder.clone().unwrap_or_default(),
            &i18n::tr_simple("search-codecs"),
        );
        insert(
            Field::Decoder,
            defaults.decoder.clone().unwrap_or_default(),
            &i18n::tr_simple("search-codecs"),
        );
        insert(
            Field::Bitrate,
            defaults.bitrate.clone().unwrap_or_else(|| "8000k".into()),
            "",
        );
        insert(
            Field::ExtraParams,
            defaults.extra_params.clone().unwrap_or_default(),
            "",
        );
        insert(
            Field::Fps,
            defaults
                .frame_rate
                .explicit()
                .map(|fps| fps.to_string())
                .unwrap_or_default(),
            "",
        );
        insert(Field::Height, defaults.height.unwrap_or(0).to_string(), "");
        insert(
            Field::RotationVersion,
            defaults.rotation_version.to_string(),
            "",
        );
        insert(
            Field::HwCodec,
            defaults.encoder.clone().unwrap_or_default(),
            "",
        );
        drop(insert);

        let mut log_text = String::new();
        if show_warning && config.other.show_warning {
            log_text.push_str(&format!("⚠ {}\n", i18n::tr_simple("warning-not-official")));
        }
        log_text.push_str(&format!(
            "{} v{} - {}\n",
            i18n::tr_simple("app-title"),
            env!("CARGO_PKG_VERSION"),
            i18n::tr_simple("ready")
        ));

        Self {
            need_video,
            need_mask,
            need_cmd,
            force: defaults.force,
            auto_crop: defaults.auto_crop,
            circle_crop: defaults.circle_crop,
            display_all: defaults.display_all,
            simple_mode: defaults.extra_params.as_deref().is_none_or(str::is_empty),
            backend: defaults.backend,
            vfr,
            fonts: fonts::Fonts::new(i18n::normalize_locale(&config.other.locale)),
            language: i18n::normalize_locale(&config.other.locale).into(),
            theme: ThemeMode::System,
            system_accent: true,
            #[cfg(windows)]
            system_colors: theme::SystemColors::observe(cx),
            accent: 0x0078d4,
            picking: false,
            job: None,
            layout: Default::default(),
            log_text,
            error_message: None,
            show_about: false,
            show_theme: false,
            menu: None,
            dragging_accent: None,
            encoder_suggestions: Vec::new(),
            decoder_suggestions: Vec::new(),
            encoder_status: None,
            decoder_status: None,
            hw_status: String::new(),
            hw_rows: Vec::new(),
            hw_request_id: 0,
            defaults,
            fields,
            entry_colors,
        }
    }

    fn field_value(&self, field: Field, cx: &App) -> String {
        self.fields
            .get(&field)
            .map_or_else(String::new, |entry| entry.read(cx).value())
    }

    fn set_field(&mut self, field: Field, value: impl Into<String>, cx: &mut App) {
        if let Some(entry) = self.fields.get(&field).cloned() {
            entry.update(cx, |entry, cx| entry.set_value(&value.into(), cx));
        }
    }

    fn field_event(&mut self, event: FieldEvent, cx: &mut Context<Self>) {
        match event.kind {
            FieldEventKind::Accepted => match event.field {
                Field::Encoder => {
                    self.encoder_suggestions.clear();
                    self.verify_codec(event.value, true, cx);
                }
                Field::Decoder => {
                    self.decoder_suggestions.clear();
                    self.verify_codec(event.value, false, cx);
                }
                _ => {}
            },
            FieldEventKind::Changed => match event.field {
                Field::Encoder if event.user_edit => {
                    self.encoder_status = None;
                    self.encoder_suggestions = if event.value.trim().is_empty() {
                        Vec::new()
                    } else {
                        ffmpeg::encoder_suggestions(&event.value, SUGGESTION_LIMIT)
                    };
                }
                Field::Decoder if event.user_edit => {
                    self.decoder_status = None;
                    self.decoder_suggestions = if event.value.trim().is_empty() {
                        Vec::new()
                    } else {
                        ffmpeg::decoder_suggestions(&event.value, SUGGESTION_LIMIT)
                    };
                }
                _ => {}
            },
        }
        cx.notify();
    }

    fn is_running(&self) -> bool {
        self.job
            .as_ref()
            .is_some_and(|job| job.status == JobStatus::Running)
    }

    fn switch_language(&mut self, language: &str, cx: &mut Context<Self>) {
        self.language = i18n::normalize_locale(language).into();
        self.fonts = fonts::Fonts::new(&self.language);
        i18n::init(&self.language);
        for field in [Field::Encoder, Field::Decoder] {
            self.fields[&field].update(cx, |entry, cx| {
                entry.placeholder = i18n::tr_simple("search-codecs").into();
                cx.notify();
            });
        }
        self.encoder_suggestions.clear();
        self.decoder_suggestions.clear();
        self.encoder_status = None;
        self.decoder_status = None;
    }
}

impl Render for Desktop {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.layout
            .sync(window, self.job.as_ref().map(JobProgress::height), cx);
        let colors = Colors::for_mode(
            self.theme,
            (!self.system_accent).then_some(self.accent),
            window.appearance(),
        );
        #[cfg(windows)]
        let colors = if self.system_accent
            && let Some(system) = &self.system_colors
        {
            Colors {
                accent: system.accent(colors.dark).unwrap_or(colors.accent),
                ..colors
            }
        } else {
            colors
        };
        self.entry_colors.set(colors);
        let editable = !self.is_running() && !self.picking;
        let can_start = editable && !self.field_value(Field::Input, cx).trim().is_empty();
        let input_picker = button("pick-input", &i18n::tr_simple("select"), editable, colors)
            .when(editable, |button| {
                button.on_click(cx.listener(Self::pick_input))
            });
        let cover_picker = button("pick-cover", &i18n::tr_simple("select"), editable, colors)
            .when(editable, |button| {
                button.on_click(cx.listener(Self::pick_cover))
            });
        let output_picker = button("pick-output", &i18n::tr_simple("select"), editable, colors)
            .when(editable, |button| {
                button.on_click(cx.listener(|view, _, _, cx| view.pick_output(Field::Output, cx)))
            });
        let mask_picker = button("pick-mask", &i18n::tr_simple("select"), editable, colors).when(
            editable,
            |button| {
                button.on_click(cx.listener(|view, _, _, cx| view.pick_output(Field::Mask, cx)))
            },
        );
        let cmd_picker = button("pick-cmd", &i18n::tr_simple("select"), editable, colors).when(
            editable,
            |button| {
                button.on_click(cx.listener(|view, _, _, cx| view.pick_output(Field::Cmd, cx)))
            },
        );
        let start_button = button("start", &i18n::tr_simple("start"), can_start, colors)
            .w(px(150.))
            .when(can_start, |button| {
                button.on_click(cx.listener(Self::start))
            });

        let root = div()
            .id("gpui-stabilizer")
            .font(self.fonts.ui.clone())
            .relative()
            .size_full()
            .bg(rgb(colors.canvas))
            .text_color(rgb(colors.text))
            .text_size(px(12.))
            .line_height(px(18.))
            .on_key_down(cx.listener(|_, event: &gpui::KeyDownEvent, window, cx| {
                if event.keystroke.key == "tab" {
                    if event.keystroke.modifiers.shift {
                        window.focus_prev(cx);
                    } else {
                        window.focus_next(cx);
                    }
                    cx.stop_propagation();
                }
            }))
            .p_2()
            .flex()
            .flex_col()
            .gap_2()
            .child(if let Some(job) = &self.job {
                self.render_processing(job, colors, cx).into_any_element()
            } else {
                div()
                    .id("editor-scroll")
                    .size_full()
                    .overflow_scroll()
                    .child(
                        div()
                            .size_full()
                            .min_w(px(984.))
                            .min_h(px(446.))
                            .flex()
                            .flex_col()
                            .gap_2()
                            .child(self.render_header(colors, editable, cx))
                            .child(self.render_editor(
                                colors,
                                editable,
                                input_picker,
                                cover_picker,
                                output_picker,
                                mask_picker,
                                cmd_picker,
                                start_button,
                                cx,
                            )),
                    )
                    .into_any_element()
            });

        if let Some(message) = self.error_message.clone() {
            root.child(self.render_error_dialog(colors, message, cx))
        } else if self.show_about {
            root.child(self.render_about_dialog(colors, cx))
        } else if self.show_theme {
            root.child(self.render_theme_dialog(colors, cx))
        } else {
            root
        }
    }
}

pub fn run(config: Config, options: ProcessingOptions, show_warning: bool) -> Result<()> {
    use std::cell::RefCell;

    i18n::init(&config.other.locale);
    std::thread::spawn(ffmpeg::refresh_codec_db);
    let launch_error = Rc::new(RefCell::new(None));
    let error_slot = Rc::clone(&launch_error);
    application().run(move |cx: &mut App| {
        cx.bind_keys([
            KeyBinding::new("backspace", Backspace, None),
            KeyBinding::new("delete", Delete, None),
            KeyBinding::new("left", Left, None),
            KeyBinding::new("right", Right, None),
            KeyBinding::new("shift-left", SelectLeft, None),
            KeyBinding::new("shift-right", SelectRight, None),
            KeyBinding::new("cmd-a", SelectAll, None),
            KeyBinding::new("ctrl-a", SelectAll, None),
            KeyBinding::new("cmd-v", Paste, None),
            KeyBinding::new("ctrl-v", Paste, None),
            KeyBinding::new("cmd-c", Copy, None),
            KeyBinding::new("ctrl-c", Copy, None),
            KeyBinding::new("cmd-x", Cut, None),
            KeyBinding::new("ctrl-x", Cut, None),
            KeyBinding::new("home", Home, None),
            KeyBinding::new("end", End, None),
            KeyBinding::new("enter", Accept, Some("TextEntry")),
        ]);
        let editor_size = size(px(1000.), px(462.));
        let bounds = Bounds::centered(None, editor_size, cx);
        let opening = cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                window_min_size: Some(size(px(640.), px(job::COMPACT_HEIGHT))),
                titlebar: Some(TitlebarOptions {
                    title: Some("Rotaeno Stabilizer".into()),
                    ..Default::default()
                }),
                ..Default::default()
            },
            move |window, cx| {
                cx.new(|cx| {
                    cx.observe_window_appearance(window, |_, window, _| window.refresh())
                        .detach();
                    Desktop::new(options, config, show_warning, cx)
                })
            },
        );
        cx.spawn(async move |cx| match opening.await {
            Ok(_) => cx.update(|cx| cx.activate(true)),
            Err(error) => {
                *error_slot.borrow_mut() = Some(anyhow::Error::from(error));
                cx.update(|cx| cx.quit());
            }
        })
        .detach();
    });
    launch_error.take().map_or(Ok(()), Err)
}

fn path_string(path: Option<&Path>) -> String {
    path.map(|path| path.to_string_lossy().into_owned())
        .unwrap_or_default()
}

fn default_sibling_path(input: &Path, suffix: &str) -> PathBuf {
    let stem = input.file_stem().unwrap_or_default().to_string_lossy();
    let mut stem = stem.trim_end_matches("_out").to_owned();
    stem.push_str(suffix);
    input.with_file_name(stem)
}

fn wordmark(dark: bool) -> Arc<Image> {
    static BLACK: OnceLock<Arc<Image>> = OnceLock::new();
    static WHITE: OnceLock<Arc<Image>> = OnceLock::new();
    let (image, bytes) = if dark {
        (
            &WHITE,
            include_bytes!(concat!(env!("OUT_DIR"), "/wordmark-white.png")).as_slice(),
        )
    } else {
        (
            &BLACK,
            include_bytes!("../ui/wordmark-black.png").as_slice(),
        )
    };
    image
        .get_or_init(|| Arc::new(Image::from_bytes(ImageFormat::Png, bytes.to_vec())))
        .clone()
}

fn app_icon() -> Arc<Image> {
    static ICON: OnceLock<Arc<Image>> = OnceLock::new();
    ICON.get_or_init(|| {
        Arc::new(Image::from_bytes(
            ImageFormat::Png,
            include_bytes!("../ui/app-icon.png").to_vec(),
        ))
    })
    .clone()
}
