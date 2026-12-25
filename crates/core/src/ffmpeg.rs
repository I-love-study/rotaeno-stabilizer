//! FFmpeg command construction, capability checks, metadata and progress.
mod command;
mod execution;
mod log;
pub use execution::{CancellationToken, Cancelled};
pub(crate) use execution::{capture, spawn};
pub(crate) use log::drain_log;
mod hardware;
mod probe;
mod progress;

pub use command::split_extra_params;
pub(crate) use command::{append_output_args, command, escape_filter_path};
pub use ffmpeg_sidecar::{
    ffprobe::ffprobe_path as find_ffprobe, paths::ffmpeg_path as find_ffmpeg,
};
pub use hardware::*;
pub use probe::VideoInfo;
pub(crate) use progress::encode_with_progress;
pub use progress::run_ffmpeg_with_progress;
