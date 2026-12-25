//! Legacy two-pass ffmpeg sendcmd-based video processing.

use crate::background::PaintMsg;
use crate::ffmpeg::{self, VideoInfo};
use crate::processing::ProcessingOptions;
use crate::rotation_calc::RotationDataExtractor;

use crate::processing::{ProcessingStage, ProgressSink, report_progress};
use anyhow::{Context, Result};
use ffmpeg_sidecar::command::FfmpegCommand;
use log::info;
use std::io::Write;
use std::path::Path;

/// Processor that extracts rotation data via ffmpeg-sidecar, generates
/// a sendcmd file, and runs ffmpeg with the rotate filter.
pub(super) fn process(
    opts: &ProcessingOptions,
    video_info: &VideoInfo,
    progress_tx: &mut ProgressSink<'_>,
) -> Result<()> {
    let input = &opts.input;
    let cmd_path = opts.cmd.as_ref();
    let height = opts.output_height();
    let cover = opts.cover.as_deref();

    let mut encoder = opts.encoder.clone();
    let mut decoder = opts.decoder.clone();

    let actual_fps = opts.frame_rate.nominal(video_info.fps);

    // Create temp directory
    let temp_dir = tempfile::tempdir()?;
    let temp_path = temp_dir.path().to_path_buf();

    // Exporting commands alone requires no video encoder or hardware benchmark.
    let encoding = opts.output.is_some() || opts.mask.is_some();
    if encoding && decoder.is_some() {
        encoder = opts.resolved_encoder(&video_info.codec, progress_tx.cancel);
    } else if encoding
        && let Ok(result) = ffmpeg::auto_hardware(&video_info.codec, progress_tx.cancel)
    {
        encoder = encoder.or_else(|| result.encoders.into_iter().next());
        decoder = decoder.or_else(|| result.decoders.into_iter().next());
        info!("Using encoder: {encoder:?}, decoder: {decoder:?}");
    }

    if encoding {
        progress_tx.codecs(decoder.as_deref(), encoder.as_deref())?;
    }
    // Rotation calculation
    let extractor = RotationDataExtractor::for_version(opts.rotation_version);
    let rotation_data = extractor.export_rotation_data_with_progress(
        input,
        (!opts.frame_rate.is_vfr()).then_some(actual_fps),
        decoder.as_deref(),
        Some((
            progress_tx,
            (video_info.duration * actual_fps).ceil().max(1.0) as u64,
        )),
    )?;
    let total_frames = rotation_data.len() as u64;
    info!("Rotation data: {} frames", total_frames);

    let cmd_lines = crate::rotation_calc::rotation_commands(&rotation_data);

    let rotate_data_path = cmd_path
        .cloned()
        .unwrap_or_else(|| temp_path.join("rotation.ffmpeg.cmd"));
    let mut commands = std::fs::OpenOptions::new()
        .write(true)
        .create(opts.force)
        .truncate(opts.force)
        .create_new(!opts.force)
        .open(&rotate_data_path)
        .with_context(|| {
            format!(
                "Cannot create rotation commands: {}",
                rotate_data_path.display()
            )
        })?;
    commands.write_all(cmd_lines.join("\n").as_bytes())?;

    if encoding {
        // Generate background and alpha
        let paint_msg = PaintMsg::from_video_info(
            video_info.height,
            video_info.width,
            height,
            cover,
            opts.circle_crop,
            opts.auto_crop,
            opts.display_all,
        )?;
        let bg_path = temp_path.join("background.png");
        let alpha_path = temp_path.join("image_alpha.png");
        paint_msg
            .background
            .save_png(&bg_path)
            .context("Failed to save background PNG")?;
        paint_msg
            .image_alpha
            .save_png(&alpha_path)
            .context("Failed to save alpha PNG")?;
        let cmd = generate_video_command(
            opts,
            &bg_path,
            &alpha_path,
            video_info,
            &paint_msg,
            &rotate_data_path,
            actual_fps,
            encoder.as_deref(),
            decoder.as_deref(),
        )?;
        report_progress(progress_tx, ProcessingStage::Encoding, 0, total_frames)?;
        ffmpeg::encode_with_progress(cmd, total_frames, progress_tx)?;
    }
    Ok(())
}

/// Decode and rotate once, then encode the requested video and/or alpha mask.
#[allow(clippy::too_many_arguments)]
fn generate_video_command(
    opts: &crate::processing::ProcessingOptions,
    background: &Path,
    alpha: &Path,
    video_info: &VideoInfo,
    paint_msg: &crate::background::PaintMsg,
    sendcmd_path: &Path,
    fps: f64,
    encoder: Option<&str>,
    decoder: Option<&str>,
) -> Result<FfmpegCommand> {
    let mut cmd = crate::ffmpeg::command();
    if opts.force {
        cmd.overwrite();
    } else {
        cmd.no_overwrite();
    }
    if let Some(codec) = decoder.filter(|s| !s.is_empty()) {
        cmd.codec_video(codec);
    }
    cmd.input(&opts.input);
    cmd.input(alpha);
    if opts.output.is_some() {
        cmd.input(background);
    }
    let rate = if opts.frame_rate.is_vfr() {
        String::new()
    } else {
        format!("fps={fps},")
    };
    let (resize_w, resize_h) = paint_msg.geometry.video_resize;
    let (crop_w, crop_h) = paint_msg.geometry.video_crop;
    let (crop_x, crop_y) = paint_msg.geometry.crop_offset;
    let (out_w, out_h) = paint_msg.geometry.output_size;
    let side = paint_msg.geometry.rotation_size;
    let sendcmd = ffmpeg::escape_filter_path(sendcmd_path)?;
    let mut graph = format!(
        "[0:v]{rate}scale={resize_w}:{resize_h},crop={crop_w}:{crop_h}:{crop_x}:{crop_y}:exact=1,setsar=1[frame];\
         [frame][1:v]alphamerge[masked];\
         [masked]sendcmd=f={sendcmd},rotate=c=black@0:ow={side}:oh=ow[rotated];\
         [rotated]pad=width=max(iw\\,{out_w}):height=max(ih\\,{out_h}):x=(ow-iw)/2:y=(oh-ih)/2:color=black@0,\
         crop={out_w}:{out_h}[layer]"
    );
    if opts.output.is_some() && opts.mask.is_some() {
        graph.push_str(";[layer]split[video_layer][mask_layer]");
    }
    if opts.output.is_some() {
        let layer = if opts.mask.is_some() {
            "video_layer"
        } else {
            "layer"
        };
        // The moving video must drive the clock. A static PNG as overlay's
        // main input would force its own (normally 25 fps) timestamps.
        graph.push_str(&format!(
            ";[{layer}]split[foreground][clock];\
             [clock]drawbox=color=black:t=fill:replace=1[canvas];\
             [canvas][2:v]overlay=eof_action=repeat:format=auto[background];\
             [background][foreground]overlay=format=auto[output]"
        ));
    }
    if opts.mask.is_some() {
        let layer = if opts.output.is_some() {
            "mask_layer"
        } else {
            "layer"
        };
        graph.push_str(&format!(";[{layer}]alphaextract[mask]"));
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
            video_info.duration + video_info.start_time,
            Some(0),
        )?;
    }
    if let Some(mask) = opts.mask.as_deref() {
        ffmpeg::append_output_args(
            &mut cmd,
            opts,
            mask,
            "[mask]",
            encoder,
            fps,
            video_info.duration + video_info.start_time,
            None,
        )?;
    }
    Ok(cmd)
}
