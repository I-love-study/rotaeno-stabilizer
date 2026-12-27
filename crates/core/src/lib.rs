pub mod geometry;
mod util;

#[cfg(not(target_family = "wasm"))]
mod background;
#[cfg(not(target_family = "wasm"))]
pub mod rotation_calc;
#[cfg(not(target_family = "wasm"))]
mod visual_rotation;

#[cfg(not(target_family = "wasm"))]
pub mod ffmpeg;
#[cfg(not(target_family = "wasm"))]
pub mod processing;

#[cfg(not(target_family = "wasm"))]
pub use processing::{
    Backend, FrameRate, InvalidOptions, ProcessingOptions, ProcessingProgress, ProcessingReport,
    ProcessingStage, RotationFilter, RotationVersion, process, process_cancellable,
    process_with_progress, run,
};

#[cfg(not(target_family = "wasm"))]
pub use ffmpeg::{CancellationToken, Cancelled};
#[cfg(not(target_family = "wasm"))]
mod progress;
#[cfg(not(target_family = "wasm"))]
pub use progress::ProgressTracker;
