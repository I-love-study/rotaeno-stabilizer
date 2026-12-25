use std::{
    path::{Path, PathBuf},
    time::Instant,
};

use pyo3::exceptions::{PyRuntimeError, PyTypeError, PyValueError};
use pyo3::prelude::*;
use rotaeno_stabilizer_core::{
    self as core, Backend, ProcessingOptions, ProcessingProgress, ProcessingStage, ProgressTracker,
    rotation_calc::RotationDataExtractor,
};

fn translate(error: anyhow::Error) -> PyErr {
    let message = format!("{error:#}");
    if let Some(io) = error.downcast_ref::<std::io::Error>() {
        return std::io::Error::new(io.kind(), message).into();
    }
    if error.is::<core::InvalidOptions>() {
        return PyValueError::new_err(message);
    }
    match error.downcast::<PyErr>() {
        Ok(callback_error) => callback_error,
        Err(_) => PyRuntimeError::new_err(message),
    }
}

fn check_input(input: &Path) -> PyResult<()> {
    input
        .metadata()
        .map_err(|e| std::io::Error::new(e.kind(), format!("{}: {e}", input.display())))?;
    Ok(())
}

fn parse_rotation_version(value: &Bound<'_, PyAny>) -> PyResult<core::RotationVersion> {
    if let Ok(version) = value.extract::<i32>() {
        return core::RotationVersion::try_from(version)
            .map_err(|error| PyValueError::new_err(error.to_string()));
    }
    if let Ok(name) = value.extract::<String>() {
        return name
            .parse()
            .map_err(|error: anyhow::Error| PyValueError::new_err(error.to_string()));
    }
    Err(PyTypeError::new_err(
        "rotation_version must be 1, 2, or 'visual'",
    ))
}

#[pyclass(frozen, get_all, module = "rotaeno_stabilizer")]
struct VideoInfo {
    width: i32,
    height: i32,
    fps: f64,
    duration: f64,
    codec: String,
    start_time: f64,
}

#[pyclass(frozen, get_all, module = "rotaeno_stabilizer")]
struct ProcessingResult {
    backend: String,
    output: Option<PathBuf>,
    mask: Option<PathBuf>,
    rotation_data: Option<PathBuf>,
    frames_processed: Option<u64>,
    elapsed: f64,
}

#[pyclass(frozen, get_all, module = "rotaeno_stabilizer")]
struct Progress {
    stage: &'static str,
    fraction: Option<f64>,
    current_frame: u64,
    total_frames: Option<u64>,
    speed_fps: Option<f64>,
    elapsed: f64,
    stage_remaining: Option<f64>,
}

/// Read video metadata. Times are in seconds.
#[pyfunction]
fn probe(py: Python<'_>, input: PathBuf) -> PyResult<VideoInfo> {
    check_input(&input)?;
    let info = py
        .detach(move || core::ffmpeg::VideoInfo::probe(input))
        .map_err(translate)?;
    Ok(VideoInfo {
        width: info.width,
        height: info.height,
        fps: info.fps,
        duration: info.duration,
        codec: info.codec,
        start_time: info.start_time,
    })
}

/// Return (timestamp_seconds, angle_degrees) pairs. Omit fps to retain source timing.
#[pyfunction]
#[pyo3(signature=(input, *, rotation_version=core::RotationVersion::V2, fps=None, decoder=None))]
fn extract_rotation(
    py: Python<'_>,
    input: PathBuf,
    #[pyo3(from_py_with = parse_rotation_version)] rotation_version: core::RotationVersion,
    fps: Option<f64>,
    decoder: Option<String>,
) -> PyResult<Vec<(f64, f64)>> {
    core::FrameRate::resolve(fps, false)
        .map_err(|error| PyValueError::new_err(error.to_string()))?;
    check_input(&input)?;
    py.detach(move || {
        RotationDataExtractor::for_version(rotation_version).export_rotation_data(
            &input,
            fps,
            decoder.as_deref(),
        )
    })
    .map_err(translate)
}

/// Stabilize a recording and write its video, mask, or rotation data to disk.
/// Progress runs on the calling thread. Raising aborts before publication.
/// Only the return value indicates success. Times are in seconds.
/// At least one output is required. Rotation data is available with Legacy.
#[pyfunction]
#[pyo3(signature = (input, output=None, *, backend="legacy", mask=None, rotation_data=None, cover=None, fps=None, vfr=false, force=false, rotation_version=core::RotationVersion::V2, height=None, encoder=None, decoder=None, bitrate=Some("8000k".to_owned()), auto_crop=true, circle_crop=true, display_all=true, progress=None))]
#[allow(clippy::too_many_arguments)]
fn stabilize(
    py: Python<'_>,
    input: PathBuf,
    output: Option<PathBuf>,
    backend: &str,
    mask: Option<PathBuf>,
    rotation_data: Option<PathBuf>,
    cover: Option<PathBuf>,
    fps: Option<f64>,
    vfr: bool,
    force: bool,
    #[pyo3(from_py_with = parse_rotation_version)] rotation_version: core::RotationVersion,
    height: Option<i32>,
    encoder: Option<String>,
    decoder: Option<String>,
    bitrate: Option<String>,
    auto_crop: bool,
    circle_crop: bool,
    display_all: bool,
    progress: Option<Py<PyAny>>,
) -> PyResult<ProcessingResult> {
    if progress.as_ref().is_some_and(|p| !p.bind(py).is_callable()) {
        return Err(PyTypeError::new_err("progress must be callable"));
    }
    let backend_name = backend.to_owned();
    let backend = match backend {
        "legacy" => Backend::Legacy,
        "pipeline" => Backend::Pipeline,
        "libplacebo" => Backend::Libplacebo,
        _ => {
            return Err(PyValueError::new_err(
                "backend must be legacy, pipeline, or libplacebo",
            ));
        }
    };
    check_input(&input)?;
    let options = ProcessingOptions {
        backend,
        input,
        output,
        mask,
        cmd: rotation_data,
        cover,
        frame_rate: core::FrameRate::resolve(fps, vfr)
            .map_err(|e| PyValueError::new_err(e.to_string()))?,
        force,
        rotation_version,
        height,
        encoder,
        decoder,
        bitrate,
        auto_crop,
        circle_crop,
        display_all,
        ..ProcessingOptions::default()
    };
    let result = py
        .detach(move || {
            let Some(callback) = progress else {
                return core::run(&options);
            };
            let mut tracker = ProgressTracker::new(&options);
            let started = Instant::now();
            let mut last = None;
            core::process_with_progress(&options, |event| {
                let ProcessingProgress::Frames {
                    stage,
                    current,
                    total,
                    fps,
                } = event
                else {
                    return Ok(());
                };
                let changed = stage != tracker.stage();
                tracker.update_frames_with_fps(stage, current, total, fps);
                if !changed
                    && current < total
                    && last.is_some_and(|at: Instant| at.elapsed().as_millis() < 100)
                {
                    return Ok(());
                }
                last = Some(Instant::now());
                let snapshot = Progress {
                    stage: match stage {
                        ProcessingStage::Preparing => "preparing",
                        ProcessingStage::Analyzing => "analyzing",
                        ProcessingStage::Encoding => "encoding",
                    },
                    fraction: tracker.percent().map(|percent| percent / 100.),
                    current_frame: current,
                    total_frames: tracker.frames().map(|(_, n)| n),
                    speed_fps: tracker.speed_fps(),
                    elapsed: started.elapsed().as_secs_f64(),
                    stage_remaining: tracker.stage_remaining_seconds(),
                };
                Python::attach(|py| callback.call1(py, (snapshot,)).map(|_| ()))?;
                Ok(())
            })
        })
        .map_err(translate)?;
    Ok(ProcessingResult {
        backend: backend_name,
        output: result.output,
        mask: result.mask,
        rotation_data: result.commands,
        frames_processed: result.frames_processed,
        elapsed: result.elapsed.as_secs_f64(),
    })
}

// Per-call state and frozen results let concurrent Python callers share this module.
#[pymodule(gil_used = false)]
fn _rotaeno_stabilizer(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_class::<VideoInfo>()?;
    module.add_class::<Progress>()?;
    module.add_class::<ProcessingResult>()?;
    module.add_function(wrap_pyfunction!(probe, module)?)?;
    module.add_function(wrap_pyfunction!(extract_rotation, module)?)?;
    module.add_function(wrap_pyfunction!(stabilize, module)?)?;
    Ok(())
}
