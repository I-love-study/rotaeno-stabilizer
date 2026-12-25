use super::*;
use futures::{FutureExt, SinkExt, StreamExt, channel::mpsc};
use rotaeno_stabilizer_core::{CancellationToken, Cancelled, process_cancellable};

pub(super) const COMPACT_HEIGHT: f32 = 210.;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum JobStatus {
    Running,
    Succeeded,
    Failed,
    Cancelled,
}

pub(super) struct JobProgress {
    pub(super) status: JobStatus,
    backend: String,
    tracker: ProgressTracker,
    elapsed: Option<Duration>,
    started: std::time::Instant,
    report: Option<ProcessingReport>,
    details: bool,
    two_pass: bool,
    stage_start: Duration,
    analysis_time: Option<Duration>,
    stage_percent: Option<f64>,
    finalizing: bool,
    rate: rotaeno_stabilizer_core::FrameRate,
    video_fps: f64,
    stats: String,
    ffmpeg_speed: Option<f64>,
    encoding_time: Option<Duration>,
    commands: Vec<String>,
    show_commands: bool,
    scroll: gpui::ScrollHandle,
    input: String,
    cancel: CancellationToken,
}

fn stage_percent(previous: Option<f64>, current: u64, total: u64) -> Option<f64> {
    if total == 0 {
        return None;
    }
    Some((100. * current as f64 / total as f64).clamp(previous.unwrap_or_default(), 99.9))
}

impl JobProgress {
    pub(super) fn height(&self) -> Pixels {
        let outputs = self.report.as_ref().map_or(0, |r| {
            [&r.output, &r.mask, &r.commands]
                .into_iter()
                .flatten()
                .count()
        });
        // Match the compact header, 10px gaps and optional rows in render_processing.
        let stages = if self.two_pass {
            usize::from(self.analysis_time.is_some() || self.status == JobStatus::Running)
                + usize::from(self.encoding_time.is_some())
        } else {
            0
        };
        let height = COMPACT_HEIGHT + stages as f32 * 28. + outputs as f32 * 62.;
        px(height + if self.details { 268. } else { 0. })
    }

    fn factor(&self) -> Option<f64> {
        self.ffmpeg_speed
            .or_else(|| (self.video_fps > 0.).then_some(self.tracker.speed_fps()? / self.video_fps))
    }

    fn live_line(&self) -> String {
        if !self.stats.is_empty() {
            return self.stats.clone();
        }
        let Some((frame, _)) = self.tracker.frames() else {
            return String::new();
        };
        let mut line = format!("frame={frame}");
        if let Some(fps) = self.tracker.speed_fps() {
            line.push_str(&format!("  fps={fps:.1}"));
        }
        if self.video_fps > 0. {
            line.push_str(&format!(
                "  time≈{}",
                clock((frame as f64 / self.video_fps) as u64)
            ));
        }
        if let Some(factor) = self.factor() {
            line.push_str(&format!("  speed≈{factor:.2}x"));
        }
        line
    }
}

fn stage_title(stage: ProcessingStage) -> &'static str {
    match stage {
        ProcessingStage::Preparing => "preprocessing",
        ProcessingStage::Analyzing => "rotation-analysis",
        ProcessingStage::Encoding => "encoding",
    }
}

fn stage_duration(elapsed: Duration) -> String {
    if elapsed.as_secs() == 0 {
        format!("{} ms", elapsed.as_millis())
    } else {
        clock(elapsed.as_secs())
    }
}

fn clock(seconds: u64) -> String {
    format!("{:02}:{:02}", seconds / 60, seconds % 60)
}

impl Desktop {
    pub(super) fn launch_job(&mut self, options: ProcessingOptions, cx: &mut Context<Self>) {
        let cancel = CancellationToken::default();
        let progress = JobProgress {
            status: JobStatus::Running,
            tracker: ProgressTracker::new(&options),
            started: std::time::Instant::now(),
            report: None,
            elapsed: None,
            details: false,
            two_pass: options.backend == Backend::Legacy
                && (options.output.is_some() || options.mask.is_some()),
            stage_start: Duration::ZERO,
            analysis_time: None,
            stage_percent: None,
            finalizing: false,
            rate: options.frame_rate,
            video_fps: 0.,
            stats: String::new(),
            ffmpeg_speed: None,
            encoding_time: None,
            commands: Vec::new(),
            show_commands: false,
            scroll: Default::default(),
            backend: i18n::tr_simple(match options.backend {
                Backend::Legacy => "legacy",
                Backend::Pipeline => "pipeline",
                Backend::Libplacebo => "libplacebo",
            }),
            input: options
                .input
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned(),
            cancel: cancel.clone(),
        };
        let summary = format!(
            "{} v{}  |  {:?}\nInput: {}\nFrame rate: {:?}  Rotation: {:?}  Filter: {:?}\n",
            i18n::tr_simple("app-title"),
            env!("CARGO_PKG_VERSION"),
            options.backend,
            options.input.display(),
            options.frame_rate,
            options.rotation_version,
            options.rotation_filter
        );
        let (mut sender, receiver) = mpsc::channel(16);
        let job = match std::thread::Builder::new()
            .name("rotaeno-processing".into())
            .spawn(move || {
                process_cancellable(&options, &cancel, |event| {
                    // Backpressure runs on the processing thread, never on the UI thread.
                    futures::executor::block_on(sender.send(event)).map_err(|_| Cancelled)?;
                    Ok(())
                })
            }) {
            Ok(job) => job,
            Err(error) => {
                self.error_message = Some(format!("Could not start processing: {error}"));
                cx.notify();
                return;
            }
        };
        self.job = Some(progress);
        self.log_text.clear();
        self.append_log(&summary);
        self.append_log(&format!("▶ {}\n", i18n::tr_simple("preprocessing")));
        cx.notify();

        let executor = cx.background_executor().clone();
        cx.spawn(async move |view, cx| {
            // Drain bursts together. Wake on the clock only while FFmpeg is quiet.
            let mut events = receiver.ready_chunks(16).fuse();
            loop {
                let batch = futures::select! {
                    batch = events.next() => match batch { Some(batch) => batch, None => break },
                    _ = executor.timer(Duration::from_secs(1)).fuse() => Vec::new(),
                };
                if view
                    .update(cx, |view, cx| {
                        for event in batch {
                            view.report(event);
                        }
                        cx.notify();
                    })
                    .is_err()
                {
                    return;
                }
            }
            let result = executor.spawn(async move { job.join() }).await;
            let _ = view.update(cx, |view, cx| {
                if let Some(job) = &mut view.job {
                    job.elapsed = Some(job.started.elapsed());
                    job.status = match &result {
                        Ok(Ok(_)) => JobStatus::Succeeded,
                        Ok(Err(error)) if error.is::<Cancelled>() => JobStatus::Cancelled,
                        _ => JobStatus::Failed,
                    };
                    if job.status == JobStatus::Failed {
                        job.details = true;
                        job.scroll.scroll_to_bottom();
                    }
                }
                match result {
                    Ok(Ok(report)) => {
                        if let Some(job) = &mut view.job {
                            let mut summary = format!(
                                "{} frames in {:.2}s\n",
                                report.frames_processed.unwrap_or_default(),
                                report.elapsed.as_secs_f64()
                            );
                            for path in [&report.output, &report.mask, &report.commands]
                                .into_iter()
                                .flatten()
                            {
                                summary.push_str(&format!("Output: {}\n", path.display()));
                            }
                            job.report = Some(report);
                            view.append_log(&summary);
                        }
                        view.append_log(&format!("✅ {}\n", i18n::tr_simple("task-finished")));
                    }
                    Ok(Err(error)) if error.is::<Cancelled>() => {
                        view.append_log(&format!("{}\n", i18n::tr_simple("job-cancelled")));
                    }
                    Ok(Err(error)) => {
                        let error = format!("{error:#}");
                        view.append_log(&format!("❌ {error}\n"));
                    }
                    Err(_) => {
                        view.append_log("❌ The processing thread stopped unexpectedly.\n");
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn report(&mut self, event: ProcessingProgress) {
        let Some(job) = self.job.as_mut() else { return };
        match event {
            ProcessingProgress::Probed(info) => {
                job.video_fps = job.rate.nominal(info.fps);
                self.append_log(&format!(
                    "Video: {}  {}x{} @ {:.2} fps  duration={:.2}s\n",
                    info.codec, info.width, info.height, info.fps, info.duration
                ));
            }
            ProcessingProgress::Command(command) => job.commands.push(command),
            ProcessingProgress::Diagnostic(line) => {
                self.append_log(&format!("{}\n", line.trim_end()))
            }
            ProcessingProgress::Stats { line, speed } => {
                job.stats = line
                    .trim_start_matches("[info]")
                    .split_whitespace()
                    .collect::<Vec<_>>()
                    .join(" ");
                job.ffmpeg_speed = (speed.is_finite() && speed > 0.).then_some(speed);
            }
            ProcessingProgress::Finalizing => {
                job.finalizing = true;
                let duration = job.started.elapsed().saturating_sub(job.stage_start);
                if job.two_pass && job.tracker.stage() == ProcessingStage::Encoding {
                    job.encoding_time = Some(duration);
                }
                let title = stage_title(job.tracker.stage());
                self.append_log(&format!(
                    "{}  {:.2}s\n{}\n",
                    i18n::tr_simple(title),
                    duration.as_secs_f64(),
                    i18n::tr_simple("job-finalizing")
                ));
            }
            ProcessingProgress::Frames {
                stage,
                current,
                total,
                fps,
            } => {
                let changed = job.tracker.stage() != stage;
                let mut message = String::new();
                if changed {
                    let elapsed = job.started.elapsed();
                    if job.tracker.stage() == ProcessingStage::Analyzing {
                        let duration = elapsed.saturating_sub(job.stage_start);
                        job.analysis_time = Some(duration);
                        message = format!(
                            "{}  {:.2}s  {}\n",
                            i18n::tr_simple("job-analysis"),
                            duration.as_secs_f64(),
                            job.live_line()
                        );
                    }
                    job.stats.clear();
                    job.ffmpeg_speed = None;
                    job.stage_percent = None;
                    job.stage_start = elapsed;
                    message.push_str(&format!("▶ {}\n", i18n::tr_simple(stage_title(stage))));
                }
                job.stage_percent = stage_percent(job.stage_percent, current, total);
                job.tracker.update_frames_with_fps(
                    stage,
                    current,
                    total,
                    fps.filter(|n| n.is_finite() && *n > 0.),
                );
                if changed {
                    self.append_log(&message);
                }
            }
        }
    }

    fn append_log(&mut self, text: &str) {
        if let Some(job) = &self.job {
            if job.scroll.max_offset().y + job.scroll.offset().y <= px(2.) {
                job.scroll.scroll_to_bottom();
            }
            self.log_text
                .push_str(&format!("[{}] ", clock(job.started.elapsed().as_secs())));
        }
        self.log_text.push_str(text);
        if self.log_text.len() > 100_000 {
            let start = self
                .log_text
                .ceil_char_boundary(self.log_text.len() - 50_000);
            self.log_text.drain(..start);
        }
    }

    fn log_snapshot(&self) -> String {
        let mut text = self.log_text.clone();
        if let Some(job) = &self.job {
            text.push_str(&job.live_line());
            if job.details && job.show_commands {
                text.push('\n');
                text.push_str(&job.commands.join("\n"));
            }
        }
        text
    }

    fn save_log(&mut self, cx: &mut Context<Self>) {
        let log = self.log_snapshot();
        let picker = cx.prompt_for_new_path(Path::new("."), Some("stabilizer.log"));
        self.picking = true;
        cx.spawn(async move |view, cx| {
            let result: Result<()> = async {
                if let Some(path) = picker.await?? {
                    cx.background_executor()
                        .spawn(async move { std::fs::write(path, log) })
                        .await?;
                }
                Ok(())
            }
            .await;
            let _ = view.update(cx, |view, cx| {
                view.picking = false;
                if let Err(error) = result {
                    view.error_message = Some(error.to_string());
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(super) fn render_processing(
        &self,
        job: &JobProgress,
        colors: Colors,
        cx: &mut Context<Self>,
    ) -> Div {
        let (title, percent, bar_color) = match job.status {
            JobStatus::Running => (
                if job.finalizing {
                    "job-finalizing"
                } else {
                    stage_title(job.tracker.stage())
                },
                job.stage_percent,
                colors.accent,
            ),
            JobStatus::Succeeded => (
                "processing-finished",
                Some(100.0),
                if colors.dark { 0x54d59b } else { 0x147448 },
            ),
            JobStatus::Cancelled => ("job-cancelled", None, colors.muted),
            JobStatus::Failed => (
                "processing-failed",
                job.stage_percent,
                if colors.dark { 0xff9c94 } else { 0xb42318 },
            ),
        };
        let fill = div().h_full().rounded_full().bg(rgb(bar_color));
        let track = div()
            .relative()
            .h(px(8.))
            .flex_shrink_0()
            .rounded_full()
            .overflow_hidden()
            .bg(rgb(if colors.dark {
                colors.control_border
            } else {
                0xd8d8d8
            }));
        let track = match (job.status, percent) {
            (JobStatus::Running, None) => track.child(
                fill.absolute().w(relative(0.24)).with_animation(
                    "progress-indeterminate",
                    Animation::new(Duration::from_millis(1250))
                        .repeat()
                        .with_max_fps(30.0),
                    |bar, position| bar.left(relative(position * 0.76)),
                ),
            ),
            (JobStatus::Running, Some(percent)) => track.child(
                fill.with_spring(
                    if job.tracker.stage() == ProcessingStage::Analyzing {
                        "analysis-fill"
                    } else {
                        "encoding-fill"
                    },
                    SpringAnimation::new(SpringConfig::new(900.0, 60.0, 1.0))
                        .to(percent as f32 / 100.0)
                        .from(0.0),
                    |bar, width| bar.w(relative(width)),
                ),
            ),
            (_, Some(percent)) => track.child(fill.w(relative(percent as f32 / 100.0))),
            (_, None) => track,
        };

        let running = job.status == JobStatus::Running;
        let cancelling = job.cancel.is_cancelled();
        let elapsed = job.report.as_ref().map_or_else(
            || job.elapsed.unwrap_or_else(|| job.started.elapsed()),
            |report| report.elapsed,
        );
        let expanded = job.details;
        let metric = |key: &str, value: String| {
            div()
                .flex_1()
                .flex()
                .flex_col()
                .gap_1()
                .child(
                    div()
                        .text_color(rgb(colors.muted))
                        .child(i18n::tr_simple(key)),
                )
                .child(
                    div()
                        .text_size(px(16.))
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .child(value),
                )
        };
        let duration = if !running && elapsed.as_secs() == 0 {
            format!("{} ms", elapsed.as_millis())
        } else {
            clock(elapsed.as_secs())
        };
        let stats = div()
            .flex()
            .items_center()
            .gap_3()
            .py_1()
            .child(metric("job-elapsed", duration))
            .when(running && !job.finalizing, |row| {
                row.child(metric(
                    "job-speed",
                    match job.tracker.speed_fps() {
                        None => "—".into(),
                        Some(fps) if fps < 10.0 => format!("{fps:.1} fps"),
                        Some(fps) => format!("{fps:.0} fps"),
                    },
                ))
                .child(metric(
                    "job-eta",
                    job.tracker
                        .stage_remaining_seconds()
                        .map_or_else(|| "—".into(), |eta| clock(eta.ceil() as u64)),
                ))
            })
            .when_some(
                job.report
                    .as_ref()
                    .and_then(|report| report.frames_processed),
                |row, frames| row.child(metric("job-frames", frames.to_string())),
            )
            .when(running && !job.finalizing, |row| {
                row.child(metric(
                    "job-factor",
                    job.factor()
                        .map_or_else(|| "—".into(), |n| format!("{n:.2}×")),
                ))
            })
            .when_some(
                job.report
                    .as_ref()
                    .and_then(|r| r.frames_processed)
                    .filter(|_| !elapsed.is_zero()),
                |row, n| {
                    row.child(metric(
                        "job-average",
                        format!("{:.1} fps", n as f64 / elapsed.as_secs_f64()),
                    ))
                },
            )
            .child(metric("implementation", job.backend.clone()));
        let stage_row = |key: &str, status: String, done: bool| {
            let color = if done {
                if colors.dark { 0x54d59b } else { 0x147448 }
            } else {
                colors.muted
            };
            div()
                .flex()
                .items_center()
                .gap_2()
                .text_color(rgb(color))
                .child(if done {
                    checkmark(color).into_any_element()
                } else {
                    div().w(px(12.)).text_center().child("○").into_any_element()
                })
                .child(div().flex_1().child(i18n::tr_simple(key)))
                .child(status)
        };
        let card = div()
            .flex()
            .flex_col()
            .w_full()
            .when(expanded, |panel| {
                panel.h_full().min_h(job.height() - px(128.))
            })
            .px(px(16.))
            .py(px(12.))
            .gap(px(10.))
            .child(
                div()
                    .truncate()
                    .text_color(rgb(colors.muted))
                    .child(job.input.clone()),
            )
            .when_some(job.analysis_time, |panel, elapsed| {
                panel.child(
                    stage_row("job-analysis", stage_duration(elapsed), true).with_animation(
                        "analysis-complete",
                        Animation::new(Duration::from_millis(220)),
                        |row, t| row.opacity(t).h(px(18. + 10. * (1. - t))),
                    ),
                )
            })
            .when_some(job.encoding_time, |panel, elapsed| {
                panel.child(stage_row("job-encode", stage_duration(elapsed), true))
            })
            .child(
                div()
                    .flex()
                    .items_center()
                    .h(px(24.))
                    .flex_shrink_0()
                    .gap_3()
                    .child(heading(title, 16.).flex_1())
                    .when_some(
                        job.tracker
                            .frames()
                            .filter(|_| job.status == JobStatus::Running),
                        |row, (current, total)| {
                            row.child(
                                div()
                                    .text_size(px(13.))
                                    .text_color(rgb(colors.muted))
                                    .child(i18n::tr(
                                        "progress-frames",
                                        &[
                                            ("current", &current.to_string()),
                                            ("total", &total.to_string()),
                                        ],
                                    )),
                            )
                        },
                    )
                    .when_some(percent, |row, percent| {
                        row.child(
                            div()
                                .w(px(70.))
                                .text_right()
                                .text_size(px(18.))
                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                .child(if percent > 0.0 && percent < 0.05 {
                                    "<0.1%".to_owned()
                                } else if percent < 100.0 {
                                    format!("{percent:.1}%")
                                } else {
                                    format!("{percent:.0}%")
                                }),
                        )
                    }),
            )
            .when(job.status != JobStatus::Cancelled, |panel| {
                panel.child(track)
            })
            .when(
                job.two_pass && running && job.analysis_time.is_none(),
                |panel| {
                    panel.child(stage_row(
                        "job-encode",
                        i18n::tr_simple("job-waiting"),
                        false,
                    ))
                },
            )
            .child(stats)
            .when_some(job.report.as_ref(), |mut panel, report| {
                for (id, path) in [
                    ("video", &report.output),
                    ("mask", &report.mask),
                    ("commands", &report.commands),
                ] {
                    if let Some(path) = path {
                        let path = std::path::absolute(path).unwrap_or_else(|_| path.clone());
                        panel = panel.child(
                            div()
                                .flex()
                                .items_center()
                                .gap_2()
                                .bg(rgb(colors.panel))
                                .px_3()
                                .py_2()
                                .rounded(px(5.))
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w(px(0.))
                                        .flex()
                                        .flex_col()
                                        .child(
                                            div()
                                                .truncate()
                                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                                .child(
                                                    path.file_name()
                                                        .unwrap_or_default()
                                                        .to_string_lossy()
                                                        .into_owned(),
                                                ),
                                        )
                                        .child(
                                            div().truncate().text_color(rgb(colors.muted)).child(
                                                path.parent()
                                                    .unwrap_or(Path::new(""))
                                                    .display()
                                                    .to_string(),
                                            ),
                                        ),
                                )
                                .child(
                                    button(id, &i18n::tr_simple("job-reveal"), true, colors)
                                        .on_click(move |_, _, cx| cx.reveal_path(&path)),
                                ),
                        );
                    }
                }
                panel
            })
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .flex_shrink_0()
                    .child(
                        button(
                            "details",
                            &format!(
                                "{} {}",
                                if expanded { "▾" } else { "▸" },
                                i18n::tr_simple(if expanded { "job-hide" } else { "job-details" })
                            ),
                            true,
                            colors,
                        )
                        .w(px(120.))
                        .on_click(cx.listener(|view, _, _, cx| {
                            if let Some(job) = &mut view.job {
                                job.details = !job.details;
                                job.scroll.scroll_to_bottom();
                            }
                            cx.notify();
                        })),
                    )
                    .when(expanded, |row| {
                        row.when(!job.commands.is_empty(), |row| {
                            row.child(
                                button(
                                    "commands-toggle",
                                    &format!(
                                        "{} {}",
                                        if job.show_commands { "▾" } else { "▸" },
                                        i18n::tr_simple("job-commands")
                                    ),
                                    true,
                                    colors,
                                )
                                .on_click(cx.listener(
                                    |view, _, _, cx| {
                                        if let Some(job) = &mut view.job {
                                            job.show_commands = !job.show_commands;
                                            job.scroll.scroll_to_bottom();
                                        }
                                        cx.notify();
                                    },
                                )),
                            )
                        })
                        .child(
                            button("copy-log", &i18n::tr_simple("job-copy"), true, colors)
                                .on_click(cx.listener(|view, _, _, cx| {
                                    cx.write_to_clipboard(ClipboardItem::new_string(
                                        view.log_snapshot(),
                                    ));
                                })),
                        )
                        .child(
                            button(
                                "save-log",
                                &i18n::tr_simple("job-save"),
                                !self.picking,
                                colors,
                            )
                            .on_click(cx.listener(|view, _, _, cx| {
                                if !view.picking {
                                    view.save_log(cx);
                                }
                            })),
                        )
                    })
                    .child(
                        if running {
                            button(
                                "cancel",
                                &i18n::tr_simple(if cancelling {
                                    "job-cancelling"
                                } else {
                                    "job-cancel"
                                }),
                                !cancelling,
                                colors,
                            )
                            .on_click(cx.listener(|view, _, _, cx| {
                                if let Some(job) = &view.job {
                                    job.cancel.cancel();
                                }
                                cx.notify();
                            }))
                        } else {
                            button(
                                "processing-back",
                                &i18n::tr_simple("job-back"),
                                true,
                                colors,
                            )
                            .on_click(cx.listener(|view, _, _, cx| {
                                view.job = None;
                                cx.notify();
                            }))
                        }
                        .ml_auto(),
                    ),
            )
            .when(expanded, |panel| {
                let lines = self.log_text.lines().map(|line| {
                    let color = if line.contains("❌")
                        || line.contains("[error]")
                        || line.contains("[fatal]")
                    {
                        if colors.dark { 0xff9c94 } else { 0xb42318 }
                    } else if line.contains("[warning]") {
                        if colors.dark { 0xffcf70 } else { 0x935600 }
                    } else {
                        colors.text
                    };
                    div().text_color(rgb(color)).child(line.to_string())
                });

                let live = job.live_line();
                panel.child(
                    div()
                        .flex()
                        .flex_col()
                        .flex_1()
                        .min_h(px(0.))
                        .rounded(px(6.))
                        .overflow_hidden()
                        .border_1()
                        .border_color(rgb(colors.border))
                        .bg(rgb(colors.panel))
                        .font(self.fonts.log.clone())
                        .text_size(px(12.))
                        .child(
                            div()
                                .id("processing-log")
                                .flex_1()
                                .min_h(px(0.))
                                .overflow_y_scroll()
                                .track_scroll(&job.scroll)
                                .my_2()
                                .px_3()
                                .children(lines)
                                .when(job.show_commands, |log| {
                                    log.children(job.commands.iter().map(|cmd| {
                                        div().text_color(rgb(colors.muted)).child(cmd.clone())
                                    }))
                                }),
                        )
                        .when(!live.is_empty(), |log| {
                            log.child(
                                div()
                                    .flex_shrink_0()
                                    .border_t_1()
                                    .border_color(rgb(colors.border))
                                    .px_3()
                                    .py_2()
                                    .bg(rgb(colors.canvas))
                                    .text_color(rgb(colors.accent))
                                    .child(live),
                            )
                        }),
                )
            });
        div().size_full().child(
            div()
                .id("job-scroll")
                .size_full()
                .overflow_y_scroll()
                .child(
                    div()
                        .w_full()
                        .flex()
                        .items_start()
                        .justify_center()
                        .when(expanded, |panel| panel.h_full())
                        .child(card),
                ),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stage_progress_is_independent_and_reserves_completion() {
        assert_eq!(stage_percent(None, 0, 0), None);
        assert_eq!(stage_percent(None, 3, 4), Some(75.));
        assert_eq!(stage_percent(Some(75.), 3, 5), Some(75.));
        assert_eq!(stage_percent(Some(75.), 5, 5), Some(99.9));
        assert_eq!(stage_percent(None, 0, 5), Some(0.));
        assert_eq!(stage_percent(None, 1, 5), Some(20.));
    }
}
