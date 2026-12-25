//! FFmpeg-bin + libplacebo custom-shader backend.
//!
//! Rotation is not sent through a CPU `sendcmd` file. The shader decodes the
//! four corner markers once per frame, then performs crop, rotation and alpha
//! masking on the GPU. For video alone the shader also draws the default
//! background. A cover or separate mask needs the original RGBA layer.

use crate::background::VideoGeometry;
use crate::ffmpeg::{self, VideoInfo};
use crate::processing::{ProcessingOptions, RotationFilter};
use crate::processing::{ProcessingStage, ProgressSink, report_progress};
use anyhow::{Context, Result};
use ffmpeg_sidecar::command::FfmpegCommand;
use log::info;
use std::fs;
use std::path::Path;

const HOOK_TEMPLATE: &str = include_str!("libplacebo_rotate_v2.hook");

pub(super) fn process(
    opts: &ProcessingOptions,
    video_info: &VideoInfo,
    progress_tx: &mut ProgressSink<'_>,
) -> Result<()> {
    ffmpeg::require_libplacebo_support()?;
    let vulkan_device =
        ffmpeg::select_vulkan_device_for_job(&opts.vulkan_device, progress_tx.cancel)?;
    info!(
        "selected Vulkan device for libplacebo: {} ({})",
        vulkan_device.init_arg, vulkan_device.description
    );
    let fps = opts.frame_rate.nominal(video_info.fps);
    let height = opts.output_height();
    let geometry = VideoGeometry::new(
        video_info.height,
        video_info.width,
        height,
        opts.circle_crop,
        opts.auto_crop,
        opts.display_all,
    )?;

    let draw_background = opts.output.is_some() && opts.cover.is_none() && opts.mask.is_none();
    let hook = build_hook(video_info, &geometry, opts.rotation_filter, draw_background);
    let temp_dir = tempfile::tempdir()?;
    let hook_path = temp_dir.path().join("rotation_v2.hook");
    fs::write(&hook_path, hook)
        .with_context(|| format!("failed to write {}", hook_path.display()))?;
    let background_path = temp_dir.path().join("background.png");
    let background =
        (!draw_background && opts.output.is_some()).then_some(background_path.as_path());
    if let Some(path) = background {
        geometry
            .background(opts.cover.as_deref())?
            .save_png(path)
            .context("failed to save background PNG")?;
    }

    let total_frames = (video_info.duration * fps).ceil().max(1.0) as u64;
    let encoder = opts.resolved_encoder(&video_info.codec, progress_tx.cancel);

    let cmd = generate_command(
        opts,
        background,
        &hook_path,
        &vulkan_device.init_arg,
        &geometry,
        fps,
        video_info,
        encoder.as_deref(),
    )?;
    progress_tx.codecs(opts.decoder.as_deref(), encoder.as_deref())?;
    report_progress(progress_tx, ProcessingStage::Encoding, 0, total_frames)?;
    ffmpeg::encode_with_progress(cmd, total_frames, progress_tx)?;

    Ok(())
}

fn build_hook(
    video_info: &VideoInfo,
    geometry: &VideoGeometry,
    rotation_filter: RotationFilter,
    draw_background: bool,
) -> String {
    let (crop_x, crop_y, crop_w, crop_h) = geometry.source_crop;
    let display_w = video_info.width as f64;
    let display_h = video_info.height as f64;
    let replacements = [
        ("@VIDEO_W@", format_number(geometry.video_crop.0 as f64)),
        ("@VIDEO_H@", format_number(geometry.video_crop.1 as f64)),
        ("@OUTPUT_W@", format_number(geometry.output_size.0 as f64)),
        ("@OUTPUT_H@", format_number(geometry.output_size.1 as f64)),
        ("@CROP_X@", format_number(crop_x / display_w)),
        ("@CROP_Y@", format_number(crop_y / display_h)),
        ("@CROP_W@", format_number(crop_w / display_w)),
        ("@CROP_H@", format_number(crop_h / display_h)),
        ("@CIRCLE_CROP@", geometry.circle_crop.to_string()),
        ("@DRAW_BACKGROUND@", draw_background.to_string()),
        ("@RING_RADIUS@", format_number(geometry.circle_radius)),
        (
            "@RING_WIDTH@",
            format_number(geometry.circle_thickness as f64),
        ),
        (
            "@ROTATION_FILTER@",
            match rotation_filter {
                RotationFilter::Bilinear => "1",
                RotationFilter::Nearest => "0",
            }
            .to_string(),
        ),
    ];

    replacements
        .into_iter()
        .fold(HOOK_TEMPLATE.to_string(), |shader, (key, value)| {
            shader.replace(key, &value)
        })
}

fn format_number(value: f64) -> String {
    format!("{value:.10}")
}

#[allow(clippy::too_many_arguments)]
fn generate_command(
    opts: &ProcessingOptions,
    background: Option<&Path>,
    hook_path: &Path,
    vulkan_init: &str,
    geometry: &VideoGeometry,
    fps: f64,
    video_info: &VideoInfo,
    encoder: Option<&str>,
) -> Result<FfmpegCommand> {
    let (output_w, output_h) = geometry.output_size;
    let start = video_info.start_time;
    let length = video_info.duration;
    let duration = start + length;
    let hook = ffmpeg::escape_filter_path(hook_path)?;
    let rate = if opts.frame_rate.is_vfr() {
        "none".to_string()
    } else {
        fps.to_string()
    };
    let mut cmd = crate::ffmpeg::command();
    if opts.force {
        cmd.overwrite();
    } else {
        cmd.no_overwrite();
    }
    cmd.args(["-init_hw_device", vulkan_init, "-filter_hw_device", "vk"]);
    let decoder = opts.decoder.as_deref();
    if let Some(codec) = decoder.filter(|s| !s.is_empty()) {
        cmd.codec_video(codec);
    }
    cmd.input(&opts.input);
    if let Some(path) = background {
        cmd.input(path);
    }
    let (format, label) = if background.is_none() && opts.mask.is_none() {
        ("yuv420p", "output")
    } else {
        ("rgba", "video")
    };
    let mut graph = format!(
        "[0:v]hwupload,libplacebo=fps={rate}:w={output_w}:h={output_h}:format={format}:custom_shader_path={hook}:upscaler=none:downscaler=none:peak_detect=false[{label}]"
    );
    if opts.output.is_some() && opts.mask.is_some() {
        graph.push_str(";[video]split[video_layer][mask_layer]");
    }
    if background.is_some() {
        let layer = if opts.mask.is_some() {
            "video_layer"
        } else {
            "video"
        };
        // Multi-input libplacebo emits the union of input timestamps in VFR
        // mode. Hold the PNG between two endpoint frames instead of adding
        // a separate CFR background clock.
        graph.push_str(&format!(
            ";[1:v]loop=loop=1:size=1:start=0,settb=AVTB,setpts=({start}+N*{length})/TB,hwupload[background];\
             [background][{layer}]libplacebo=inputs=2:fps={rate}:w={output_w}:h={output_h}:format=yuv420p:upscaler=none:downscaler=none:peak_detect=false[output]"
        ));
    }
    if opts.mask.is_some() {
        let layer = if opts.output.is_some() {
            "mask_layer"
        } else {
            "video"
        };
        graph.push_str(&format!(
            ";[{layer}]hwdownload,format=rgba,alphaextract[mask]"
        ));
    }
    cmd.filter_complex(graph);
    if let Some(output) = opts.output.as_deref() {
        ffmpeg::append_output_args(
            &mut cmd,
            opts,
            output,
            "[output]",
            encoder,
            fps,
            duration,
            Some(0),
        )?;
    }
    if let Some(mask) = opts.mask.as_deref() {
        ffmpeg::append_output_args(&mut cmd, opts, mask, "[mask]", encoder, fps, duration, None)?;
    }
    Ok(cmd)
}
