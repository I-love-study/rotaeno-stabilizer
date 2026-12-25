mod background;
pub mod rotation_calc;
mod util;
mod visual_rotation;

pub mod ffmpeg;
pub mod processing;

pub use processing::{
    Backend, FrameRate, InvalidOptions, ProcessingOptions, ProcessingProgress, ProcessingReport,
    ProcessingStage, RotationFilter, RotationVersion, process, process_cancellable,
    process_with_progress, run,
};

pub use ffmpeg::{CancellationToken, Cancelled};
mod progress;
pub use progress::ProgressTracker;
