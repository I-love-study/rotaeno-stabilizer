use crate::processing::ProgressSink;
use anyhow::{Context, Result, anyhow};
use ffmpeg_sidecar::{command::FfmpegCommand, event::FfmpegEvent};
use log::debug;
use std::{ffi::OsString, sync::mpsc::Sender};

/// Run an ffmpeg command and collect progress/stderr using ffmpeg-sidecar's iterator.
///
/// Returns the recent stderr tail and the highest reported frame count.
/// Reports encoding stage frame counts through progress_tx.
pub fn run_ffmpeg_with_progress(
    args: &[OsString],
    total_frames_estimate: u64,
    progress_tx: Sender<crate::processing::ProcessingProgress>,
) -> Result<(String, u64)> {
    let mut cmd = crate::ffmpeg::command();
    cmd.args(args);
    encode_with_progress(
        cmd,
        total_frames_estimate,
        &mut ProgressSink {
            cancel: &Default::default(),
            notify: &mut |event| {
                let _ = progress_tx.send(event);
                Ok(())
            },
        },
    )
}

pub(crate) fn encode_with_progress(
    mut cmd: FfmpegCommand,
    total_frames_estimate: u64,
    progress_tx: &mut crate::processing::ProgressSink<'_>,
) -> Result<(String, u64)> {
    debug!("Running ffmpeg (sidecar): {:?}", cmd.get_args());
    // sidecar parses stderr's normal FFmpeg stats into Progress events.
    // -progress on stdout + -nostats bypasses that parser entirely.
    cmd.arg("-stats");
    progress_tx.command(&cmd)?;

    let child = super::spawn(&mut cmd, progress_tx.cancel)?;
    let iter = child
        .child()
        .iter()
        .context("Failed to get ffmpeg event iterator")?;

    let mut stderr_output = String::new();
    let mut warnings = 0;
    let mut last_fps = None;
    let mut max_frame: u64 = 0;

    for event in iter {
        match event {
            FfmpegEvent::Progress(p) => {
                (progress_tx.notify)(crate::ProcessingProgress::Stats {
                    line: p.raw_log_message.trim().to_owned(),
                    speed: f64::from(p.speed),
                })?;
                let frame = p.frame as u64;
                // FFmpeg can revise the rate while the encoder is flushing the same frame.
                if frame > 0 {
                    max_frame = max_frame.max(frame);
                    last_fps = Some(f64::from(p.fps));
                    crate::processing::report_progress_with_fps(
                        progress_tx,
                        crate::processing::ProcessingStage::Encoding,
                        frame,
                        total_frames_estimate.max(frame),
                        last_fps,
                    )?;
                }
            }
            FfmpegEvent::Log(level, msg) => {
                let level_str = match level {
                    ffmpeg_sidecar::event::LogLevel::Info => "info",
                    ffmpeg_sidecar::event::LogLevel::Warning => "warning",
                    ffmpeg_sidecar::event::LogLevel::Error => "error",
                    ffmpeg_sidecar::event::LogLevel::Fatal => "fatal",
                    _ => "log",
                };
                let prefix = format!("[{level_str}]");
                let msg = msg.trim().strip_prefix(&prefix).unwrap_or(&msg).trim();
                // Bound repeated warnings independently of the stderr tail, so a
                // chatty decoder cannot stall encoding on the UI channel.
                if matches!(level_str, "error" | "fatal")
                    || (level_str == "warning" && warnings < 32)
                {
                    if level_str == "warning" {
                        warnings += 1;
                    }
                    (progress_tx.notify)(crate::ProcessingProgress::Diagnostic(format!(
                        "{prefix} {msg}"
                    )))?;
                    if warnings == 32 && level_str == "warning" {
                        (progress_tx.notify)(crate::ProcessingProgress::Diagnostic(
                            "[warning] Further FFmpeg warnings suppressed".into(),
                        ))?;
                    }
                }
                stderr_output.push_str(&format!("{prefix} {msg}\n"));
            }
            FfmpegEvent::Error(err) => {
                stderr_output.push_str(&format!("[error] {}\n", err));
            }
            FfmpegEvent::Done => break,
            _ => {}
        }
        // Keep recent diagnostics even if a decoder warns for every frame.
        super::log::trim(&mut stderr_output);
    }

    let status = child.wait().context("Failed to wait for ffmpeg")?;
    if !status.success() {
        return Err(anyhow!("ffmpeg exited with {}\n{}", status, stderr_output));
    }
    if max_frame > 0 {
        crate::processing::report_progress_with_fps(
            progress_tx,
            crate::processing::ProcessingStage::Encoding,
            max_frame,
            max_frame,
            last_fps,
        )?;
    }
    Ok((stderr_output, max_frame))
}

#[cfg(test)]
mod tests {
    use crate::ProcessingProgress;

    #[test]
    #[ignore = "requires ffmpeg with lavfi"]
    fn forwards_ffmpeg_stats_before_completion() -> anyhow::Result<()> {
        let args = [
            "-re",
            "-f",
            "lavfi",
            "-i",
            "testsrc2=s=96x64:r=20:d=2",
            "-f",
            "null",
            "-",
        ];
        let (tx, rx) = std::sync::mpsc::channel();
        let (_, max) = super::run_ffmpeg_with_progress(&args.map(Into::into), 40, tx)?;
        let events: Vec<_> = rx.into_iter().collect();
        assert!(events.iter().any(
            |event| matches!(event, ProcessingProgress::Command(cmd) if cmd.contains("-stats"))
        ));
        assert!(events.iter().any(|event| matches!(event, ProcessingProgress::Stats{line,..} if line.contains("frame=") && line.contains("fps="))));
        let samples: Vec<_> = events
            .into_iter()
            .filter_map(|event| match event {
                ProcessingProgress::Frames {
                    current,
                    fps: Some(rate),
                    ..
                } => Some((current, rate)),
                _ => None,
            })
            .collect();
        eprintln!("FFmpeg samples: {samples:?}");
        assert_eq!(max, 40);
        assert!(samples.iter().any(|&(frame, fps)| frame < max && fps > 0.));
        Ok(())
    }
}
