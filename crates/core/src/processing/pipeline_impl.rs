//! Decode once, rotate/composite with Vello CPU, and encode video and/or mask.
//! Rawvideo pipes have no per-frame timestamps, so this backend outputs CFR.

use crate::background::{VideoGeometry, brush, circle_alpha};
use crate::ffmpeg::{self, VideoInfo};
use crate::processing::{
    ProcessingOptions, ProcessingStage, ProgressSink, RotationFilter, report_progress,
};
use crate::rotation_calc::RotationDataExtractor;
use crate::util::{new_pixmap, zeroed_buffer};
use anyhow::{Context, Result, anyhow};

use log::info;
use std::io::{BufReader, BufWriter, Read, Write};
use std::sync::Arc;
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};
use vello_cpu::{
    Mask, RenderContext, Resources,
    color::palette::css,
    kurbo::{Affine, Rect},
    peniko::ImageQuality,
};

#[allow(clippy::too_many_arguments)]
fn run_pipeline(
    opts: &ProcessingOptions,
    extractor: &RotationDataExtractor,
    video_info: &VideoInfo,
    geometry: &VideoGeometry,
    fps: f64,
    encoder: Option<&str>,
    progress_tx: &mut ProgressSink<'_>,
) -> Result<()> {
    let (video_w, video_h) = (video_info.width as u32, video_info.height as u32);
    let (crop_w, crop_h) = geometry.video_crop;
    let (out_w, out_h) = geometry.output_size;

    let src_frame_bytes = (video_w as usize)
        .checked_mul(video_h as usize)
        .and_then(|size| size.checked_mul(3))
        .context("Source frame size overflow")?;
    let total = (video_info.duration * fps).ceil().max(1.0) as u64;

    let mut dec_cmd = ffmpeg::command();
    dec_cmd
        .hide_banner()
        .args(["-loglevel", "error"])
        .no_audio();
    if let Some(decoder) = opts.decoder.as_deref().filter(|s| !s.is_empty()) {
        dec_cmd.codec_video(decoder);
    }
    dec_cmd
        .input(&opts.input)
        .map("0:v:0")
        .filter(format!("fps={fps}"))
        .fps_mode("passthrough")
        .rawvideo();
    progress_tx.codecs(opts.decoder.as_deref(), encoder)?;
    progress_tx.command(&dec_cmd)?;
    let dec_child = ffmpeg::spawn(&mut dec_cmd, progress_tx.cancel)?;
    let mut dec_reader = BufReader::new(
        dec_child
            .child()
            .take_stdout()
            .context("No decoder stdout")?,
    );
    let dec_log = ffmpeg::drain_log(
        dec_child
            .child()
            .take_stderr()
            .context("No decoder stderr")?,
    );

    // Both outputs consume the same processed frames. Stdin writers are
    // dropped before waiting for the encoders, including on error paths.
    let mut children = Vec::new();
    let mut writers = Vec::new();
    for (path, mask) in [
        (opts.output.as_deref(), false),
        (opts.mask.as_deref(), true),
    ] {
        let Some(path) = path else {
            continue;
        };
        let mut cmd = ffmpeg::command();
        cmd.hide_banner()
            .args(["-loglevel", "error"])
            .arg(if opts.force { "-y" } else { "-n" })
            .args(["-itsoffset", &video_info.start_time.to_string()])
            .format("rawvideo")
            .pix_fmt(if mask { "gray" } else { "rgba" })
            .size(out_w, out_h)
            .args(["-framerate", &fps.to_string()])
            .input("pipe:0");
        if !mask {
            cmd.input(&opts.input);
        }
        ffmpeg::append_output_args(
            &mut cmd,
            opts,
            path,
            "0:v:0",
            encoder,
            fps,
            video_info.duration + video_info.start_time,
            (!mask).then_some(1),
        )?;
        progress_tx.command(&cmd)?;
        let child = ffmpeg::spawn(&mut cmd, progress_tx.cancel)?;
        let stdin = child.child().take_stdin().context("No encoder stdin")?;
        let log = ffmpeg::drain_log(child.child().take_stderr().context("No encoder stderr")?);
        children.push((child, log));
        writers.push((BufWriter::new(stdin), mask));
    }

    // A real four-buffer pool lets decoding overlap frame processing.
    let (frame_tx, frame_rx) = mpsc::sync_channel::<Vec<u8>>(4);
    let (recycle_tx, recycle_rx) = mpsc::sync_channel::<Vec<u8>>(4);
    for _ in 0..3 {
        recycle_tx.send(zeroed_buffer(src_frame_bytes)?)?;
    }
    let reader = thread::spawn(move || -> Result<u64> {
        let mut buf = zeroed_buffer(src_frame_bytes)?;
        let mut count = 0;
        loop {
            let bytes = dec_reader.read(&mut buf)?;
            if bytes == 0 {
                break;
            }
            dec_reader
                .read_exact(&mut buf[bytes..])
                .context("Truncated decoded frame")?;
            if frame_tx.send(buf).is_err() {
                break;
            }
            count += 1;
            buf = match recycle_rx.recv() {
                Ok(buf) => buf,
                Err(_) => break,
            };
        }
        Ok(count)
    });

    // An opaque video and its mask have identical coverage. Draw the same
    // transformed rectangle in white for mask output, without sampling RGB.
    let mut canvas = new_pixmap(out_w, out_h)?;
    let mut ctx = RenderContext::new(canvas.width(), canvas.height());
    let mut resources = Resources::new();
    let circle = if geometry.circle_crop {
        Some(Mask::from_parts(
            circle_alpha(geometry.output_size, crop_w)?,
            canvas.width(),
            canvas.height(),
        ))
    } else {
        None
    };
    let mut mask_frame = opts
        .mask
        .as_ref()
        .map(|_| zeroed_buffer(out_w as usize * out_h as usize))
        .transpose()?;
    let (crop_x, crop_y) = geometry.crop_offset;
    let direct = geometry.video_resize == (video_w, video_h)
        && crop_x + crop_w <= video_w
        && crop_y + crop_h <= video_h;
    let (src_w, src_h) = if direct {
        (crop_w, crop_h)
    } else {
        (video_w, video_h)
    };
    let mut video = if opts.output.is_some() {
        Some((
            brush(Arc::new(geometry.background(opts.cover.as_deref())?)),
            Arc::new(new_pixmap(src_w, src_h)?),
        ))
    } else {
        None
    };
    let quality = match opts.rotation_filter {
        RotationFilter::Nearest => ImageQuality::Low,
        RotationFilter::Bilinear => ImageQuality::Medium,
    };
    let canvas_rect = Rect::new(0., 0., out_w as f64, out_h as f64);
    let crop_rect = Rect::new(0., 0., crop_w as f64, crop_h as f64);
    let sampling = if direct {
        Affine::IDENTITY
    } else {
        // Map source pixels into the crop before rotating the rectangle.
        Affine::translate((-(crop_x as f64), -(crop_y as f64)))
            * Affine::scale_non_uniform(
                geometry.video_resize.0 as f64 / video_w as f64,
                geometry.video_resize.1 as f64 / video_h as f64,
            )
    };
    let mut count = 0;
    let mut last_progress_report = Instant::now();
    report_progress(progress_tx, ProcessingStage::Encoding, 0, total)?;
    while let Ok(buf) = frame_rx.recv() {
        progress_tx.cancel.check()?;
        let angle = extractor.compute_frame_rotation(&buf, video_w, video_h);
        let rotation = Affine::translate(canvas_rect.center().to_vec2())
            * Affine::rotate(angle.to_radians())
            * Affine::translate(-crop_rect.center().to_vec2());
        if let Some(gray) = &mut mask_frame {
            ctx.reset();
            ctx.set_transform(rotation);
            if let Some(mask) = &circle {
                ctx.set_mask(mask.clone());
            }
            ctx.set_paint(css::WHITE);
            ctx.fill_rect(&crop_rect);
            ctx.flush();
            ctx.render(&mut canvas, &mut resources);
            for (v, pixel) in gray
                .iter_mut()
                .zip(canvas.data_as_u8_slice().chunks_exact(4))
            {
                *v = pixel[3];
            }
        }
        if let Some((background, src)) = &mut video {
            // Release the last frame's brush before reusing its allocation.
            ctx.reset();
            ctx.set_paint(background.clone());
            ctx.fill_rect(&canvas_rect);
            let data = Arc::make_mut(src).data_as_u8_slice_mut();
            if direct {
                let x = crop_x as usize * 3;
                let width = crop_w as usize * 3;
                for (row, dst) in buf
                    .chunks_exact(video_w as usize * 3)
                    .skip(crop_y as usize)
                    .zip(data.chunks_exact_mut(crop_w as usize * 4))
                {
                    expand_rgb(&row[x..x + width], dst);
                }
            } else {
                expand_rgb(&buf, data);
            }
            ctx.set_transform(rotation);
            ctx.set_paint_transform(sampling);
            if let Some(mask) = &circle {
                ctx.set_mask(mask.clone());
            }
            ctx.set_paint(brush(src.clone()).with_quality(quality));
            ctx.fill_rect(&crop_rect);
            ctx.flush();
            ctx.render(&mut canvas, &mut resources);
        }
        let write_result = writers.iter_mut().try_for_each(|(writer, mask)| {
            let data = if *mask {
                mask_frame.as_deref().expect("mask output has a buffer")
            } else {
                canvas.data_as_u8_slice()
            };
            writer.write_all(data)
        });
        if let Err(error) = write_result {
            let _ = dec_child.child().kill();
            drop(writers);
            let mut diagnostics = String::new();
            for (child, log) in children {
                let _ = child.child().kill();
                let _ = child.wait();
                if let Ok(Ok(text)) = log.join() {
                    diagnostics.push_str(&text);
                }
            }
            return Err(anyhow!(
                "Failed to write encoder frame: {error}\n{diagnostics}"
            ));
        }
        count += 1;
        if count == 1 || last_progress_report.elapsed() >= Duration::from_millis(250) {
            report_progress(
                progress_tx,
                ProcessingStage::Encoding,
                count,
                total.max(count),
            )?;
            last_progress_report = Instant::now();
        }
        // EOF can close the recycle receiver while queued frames remain.
        let _ = recycle_tx.send(buf);
    }
    for (writer, _) in &mut writers {
        writer.flush().context("Failed to flush encoder")?;
    }
    drop(writers);
    reader
        .join()
        .map_err(|_| anyhow!("Frame reader panicked"))??;
    let dec_status = dec_child.wait()?;
    let dec_text = dec_log
        .join()
        .map_err(|_| anyhow!("Decoder log reader panicked"))??;
    anyhow::ensure!(
        dec_status.success(),
        "Decoder failed ({dec_status}):\n{dec_text}"
    );
    for (child, log) in children {
        let status = child.wait()?;
        let text = log
            .join()
            .map_err(|_| anyhow!("Encoder log reader panicked"))??;
        anyhow::ensure!(status.success(), "Encoder failed ({status}):\n{text}");
    }
    anyhow::ensure!(count > 0, "No frames decoded");
    report_progress(progress_tx, ProcessingStage::Encoding, count, count)?;
    info!("Pipeline completed: {count} frames processed");
    Ok(())
}

fn expand_rgb(rgb: &[u8], rgba: &mut [u8]) {
    for (src, dst) in rgb
        .as_chunks::<3>()
        .0
        .iter()
        .zip(rgba.as_chunks_mut::<4>().0)
    {
        dst[..3].copy_from_slice(src);
        dst[3] = 255;
    }
}

pub(super) fn process(
    opts: &ProcessingOptions,
    video_info: &VideoInfo,
    progress_tx: &mut ProgressSink<'_>,
) -> Result<()> {
    let fps = opts.frame_rate.nominal(video_info.fps);
    let geometry = VideoGeometry::new(
        video_info.height,
        video_info.width,
        opts.output_height(),
        opts.circle_crop,
        opts.auto_crop,
        opts.display_all,
    )?;
    let encoder = opts.resolved_encoder(&video_info.codec, progress_tx.cancel);
    run_pipeline(
        opts,
        &RotationDataExtractor::for_version(opts.rotation_version),
        video_info,
        &geometry,
        fps,
        encoder.as_deref(),
        progress_tx,
    )
}
