//! Shared validation, processing and output staging for all backends.

mod legacy_impl;
mod libplacebo_impl;
mod pipeline_impl;

use crate::ffmpeg::VideoInfo;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::mpsc;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Backend {
    #[default]
    Legacy,
    Pipeline,
    Libplacebo,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProcessingStage {
    Preparing,
    Analyzing,
    Encoding,
}

#[derive(Debug, Clone)]
pub enum ProcessingProgress {
    Probed(VideoInfo),
    /// Actual FFmpeg invocation, after automatic codec selection.
    Command(String),
    Diagnostic(String),
    /// Replace the previous FFmpeg status line in place.
    Stats {
        line: String,
        speed: f64,
    },
    Finalizing,
    Frames {
        stage: ProcessingStage,
        current: u64,
        total: u64,
        /// Throughput from the same FFmpeg stats line, when available.
        fps: Option<f64>,
    },
}

pub(crate) struct ProgressSink<'a> {
    pub cancel: &'a crate::CancellationToken,
    pub notify: &'a mut dyn FnMut(ProcessingProgress) -> anyhow::Result<()>,
}

impl ProgressSink<'_> {
    pub fn command(&mut self, cmd: &ffmpeg_sidecar::command::FfmpegCommand) -> anyhow::Result<()> {
        let args = cmd
            .get_args()
            .map(|arg| format!("{arg:?}"))
            .collect::<Vec<_>>()
            .join(" ");
        (self.notify)(ProcessingProgress::Command(format!("ffmpeg {args}")))
    }

    pub fn codecs(&mut self, decoder: Option<&str>, encoder: Option<&str>) -> anyhow::Result<()> {
        let decoder = decoder.filter(|s| !s.is_empty()).unwrap_or("auto");
        let encoder = encoder.filter(|s| !s.is_empty()).unwrap_or("auto");
        (self.notify)(ProcessingProgress::Diagnostic(format!(
            "Decoder={decoder}  Encoder={encoder}"
        )))
    }
}

pub(crate) fn report_progress(
    tx: &mut ProgressSink<'_>,
    stage: ProcessingStage,
    current: u64,
    total: u64,
) -> anyhow::Result<()> {
    report_progress_with_fps(tx, stage, current, total, None)
}

pub(crate) fn report_progress_with_fps(
    tx: &mut ProgressSink<'_>,
    stage: ProcessingStage,
    current: u64,
    total: u64,
    fps: Option<f64>,
) -> anyhow::Result<()> {
    tx.cancel.check()?;
    (tx.notify)(ProcessingProgress::Frames {
        stage,
        current,
        total,
        fps,
    })
}

mod options;
mod output;
pub use options::{
    FrameRate, ProcessingOptions, RotationFilter, RotationVersion, determine_actual_fps,
};
#[cfg(test)]
use options::{path_identity, same_path};
use output::write_outputs;

#[derive(Debug)]
pub struct ProcessingReport {
    pub backend: Backend,
    pub output: Option<PathBuf>,
    pub mask: Option<PathBuf>,
    pub commands: Option<PathBuf>,
    /// Observed frame count for the final stage, if available.
    pub frames_processed: Option<u64>,
    pub elapsed: std::time::Duration,
}

/// Compatibility entry point for channel consumers. Dropping the receiver is allowed.
pub fn process(
    opts: &ProcessingOptions,
    tx: mpsc::Sender<ProcessingProgress>,
) -> anyhow::Result<()> {
    process_with_progress(opts, |event| {
        let _ = tx.send(event);
        Ok(())
    })
    .map(|_| ())
}

pub fn run(opts: &ProcessingOptions) -> anyhow::Result<ProcessingReport> {
    process_with_progress(opts, |_| Ok(()))
}

/// Callbacks run synchronously. An error aborts the job before staged files are published.
/// Only a successful return indicates that all outputs have been published.
pub fn process_with_progress(
    opts: &ProcessingOptions,
    notify: impl FnMut(ProcessingProgress) -> anyhow::Result<()>,
) -> anyhow::Result<ProcessingReport> {
    process_cancellable(opts, &crate::CancellationToken::default(), notify)
}

/// Cancellation interrupts streaming FFmpeg jobs. Once publication begins,
/// finish the whole commit or roll it back on error.
pub fn process_cancellable(
    opts: &ProcessingOptions,
    cancel: &crate::CancellationToken,
    mut notify: impl FnMut(ProcessingProgress) -> anyhow::Result<()>,
) -> anyhow::Result<ProcessingReport> {
    let start = std::time::Instant::now();
    report_progress(
        &mut ProgressSink {
            cancel,
            notify: &mut notify,
        },
        ProcessingStage::Preparing,
        0,
        0,
    )?;
    cancel.check()?;
    opts.validate().map_err(|e| e.context(InvalidOptions))?;
    let video_info = VideoInfo::probe(&opts.input)?;
    cancel.check()?;
    notify(ProcessingProgress::Probed(video_info.clone()))?;
    cancel.check()?;
    let processor = match opts.backend {
        Backend::Legacy => legacy_impl::process,
        Backend::Pipeline => pipeline_impl::process,
        Backend::Libplacebo => libplacebo_impl::process,
    };
    let mut frames_processed = None;
    write_outputs(opts, |staged| {
        let result = processor(
            staged,
            &video_info,
            &mut ProgressSink {
                cancel,
                notify: &mut |event| {
                    if let ProcessingProgress::Frames { current, .. } = &event {
                        frames_processed = (*current > 0).then_some(*current);
                    }
                    notify(event)
                },
            },
        );
        cancel.check()?;
        result?;
        notify(ProcessingProgress::Finalizing)?;
        cancel.check()
    })?;
    Ok(ProcessingReport {
        backend: opts.backend,
        output: opts.output.clone(),
        mask: opts.mask.clone(),
        commands: opts.cmd.clone(),
        frames_processed,
        elapsed: start.elapsed(),
    })
}

#[derive(Debug)]
pub struct InvalidOptions;
impl std::fmt::Display for InvalidOptions {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Invalid processing options")
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn force_cannot_overwrite_cover() {
        let dir = tempfile::tempdir().unwrap();
        let cover = dir.path().join("cover.png");
        std::fs::write(&cover, b"original").unwrap();
        let opts = super::ProcessingOptions {
            input: dir.path().join("source.mp4"),
            cmd: Some(cover.clone()),
            cover: Some(cover),
            force: true,
            ..Default::default()
        };
        assert!(opts.validate().unwrap_err().to_string().contains("cover"));
    }

    #[test]
    fn failed_encoding_preserves_all_destinations_and_cleans_staging() {
        let dir = tempfile::tempdir().unwrap();
        let opts = super::ProcessingOptions {
            output: Some(dir.path().join("video.mp4")),
            mask: Some(dir.path().join("mask.mp4")),
            cmd: Some(dir.path().join("rotate.cmd")),
            force: true,
            ..Default::default()
        };
        for path in [&opts.output, &opts.mask, &opts.cmd].into_iter().flatten() {
            std::fs::write(path, b"original").unwrap();
        }
        let result = super::write_outputs(&opts, |staged| {
            for path in [&staged.output, &staged.mask, &staged.cmd]
                .into_iter()
                .flatten()
            {
                std::fs::write(path, b"partial")?;
            }
            anyhow::bail!("encoder failed")
        });
        assert!(result.is_err());
        for path in [&opts.output, &opts.mask, &opts.cmd].into_iter().flatten() {
            assert_eq!(std::fs::read(path).unwrap(), b"original");
        }
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 3);
    }

    #[test]
    fn publishes_complete_output_and_respects_no_clobber() {
        let dir = tempfile::tempdir().unwrap();
        let destination = dir.path().join("video.mp4");
        let mut opts = super::ProcessingOptions {
            output: Some(destination.clone()),
            ..Default::default()
        };
        let encode = |staged: &super::ProcessingOptions| -> anyhow::Result<()> {
            let path = staged.output.as_ref().unwrap();
            assert_eq!(path.extension().unwrap(), "mp4");
            std::fs::write(path, b"complete")?;
            Ok(())
        };
        super::write_outputs(&opts, encode).unwrap();
        assert_eq!(std::fs::read(&destination).unwrap(), b"complete");
        std::fs::write(&destination, b"other job").unwrap();
        assert!(super::write_outputs(&opts, encode).is_err());
        assert_eq!(std::fs::read(&destination).unwrap(), b"other job");
        opts.force = true;
        super::write_outputs(&opts, encode).unwrap();
        assert_eq!(std::fs::read(&destination).unwrap(), b"complete");
    }

    #[cfg(windows)]
    #[test]
    fn uncreated_paths_compare_unicode_case_without_losing_native_names() {
        use std::os::windows::ffi::{OsStrExt, OsStringExt};
        let dir = tempfile::tempdir().unwrap();
        assert!(
            super::same_path(
                &dir.path().join("\u{c4}.mp4"),
                &dir.path().join("\u{e4}.mp4")
            )
            .unwrap()
        );
        let native = std::ffi::OsString::from_wide(&[0xd800, b'X' as u16]);
        let identity = super::path_identity(&dir.path().join(native)).unwrap();
        assert_eq!(
            identity
                .file_name()
                .unwrap()
                .encode_wide()
                .collect::<Vec<_>>(),
            [0xd800, b'x' as u16]
        );
    }

    #[test]
    fn rejects_hard_link_aliases_for_input_and_outputs() {
        let dir = tempfile::tempdir().unwrap();
        let input = dir.path().join("input.mp4");
        let alias = dir.path().join("rotation.cmd");
        std::fs::write(&input, b"original video").unwrap();
        std::fs::hard_link(&input, &alias).unwrap();
        let mut opts = super::ProcessingOptions {
            input: input.clone(),
            cmd: Some(alias),
            force: true,
            ..Default::default()
        };
        assert!(
            opts.validate()
                .unwrap_err()
                .to_string()
                .contains("must not overwrite the input")
        );
        assert_eq!(std::fs::read(&input).unwrap(), b"original video");
        let output = dir.path().join("output.mp4");
        let mask = dir.path().join("mask.mp4");
        std::fs::write(&output, b"existing output").unwrap();
        std::fs::hard_link(&output, &mask).unwrap();
        opts.cmd = None;
        opts.output = Some(output);
        opts.mask = Some(mask);
        assert!(
            opts.validate()
                .unwrap_err()
                .to_string()
                .contains("must be distinct")
        );
        opts.mask = Some(dir.path().join("./output.mp4"));
        assert!(opts.validate().is_err());
        opts.mask = Some(dir.path().join("new-mask.mp4"));
        assert!(opts.validate().is_ok());
        opts.force = false;
        assert!(
            opts.validate()
                .unwrap_err()
                .to_string()
                .contains("already exists")
        );
    }
}
