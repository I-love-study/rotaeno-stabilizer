//! Decode once, rotate/composite with tiny-skia, and encode video and/or mask.
//! Rawvideo pipes have no per-frame timestamps, so this backend outputs CFR.

use crate::background::PaintMsg;
use crate::ffmpeg::{self, VideoInfo};
use crate::processing::{
    ProcessingOptions, ProcessingStage, ProgressSink, RotationFilter, report_progress,
};
use crate::rotation_calc::RotationDataExtractor;
use crate::util::{new_pixmap, zeroed_buffer};
use anyhow::{Context, Result, anyhow};

use log::info;
use std::io::{BufReader, BufWriter, Read, Write};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};
use tiny_skia::{Color, Mask, MaskType, PixmapPaint, Transform};

#[allow(clippy::too_many_arguments)]
fn run_pipeline(
    opts: &ProcessingOptions,
    extractor: &RotationDataExtractor,
    video_info: &VideoInfo,
    paint: &PaintMsg,
    fps: f64,
    encoder: Option<&str>,
    progress_tx: &mut ProgressSink<'_>,
) -> Result<()> {
    let (video_w, video_h) = (video_info.width as u32, video_info.height as u32);
    let (crop_w, crop_h) = paint.geometry.video_crop;
    let (out_w, out_h) = paint.geometry.output_size;
    let square_size = paint.geometry.rotation_size;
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

    // For an integer crop without resizing, convert just the visible RGB rows.
    // Sampling the rotation markers still uses the original, uncropped frame.
    let (crop_x, crop_y) = paint.geometry.crop_offset;
    let direct = paint.geometry.video_resize == (video_w, video_h)
        && crop_x + crop_w <= video_w
        && crop_y + crop_h <= video_h;
    let mut source = if direct {
        None
    } else {
        Some(new_pixmap(video_w, video_h).context("Cannot allocate source pixmap")?)
    };
    let mut cropped = new_pixmap(crop_w, crop_h).context("Cannot allocate crop pixmap")?;
    let alpha = Mask::from_pixmap(paint.image_alpha.as_ref(), MaskType::Alpha);
    let mut rotated =
        new_pixmap(square_size, square_size).context("Cannot allocate rotation pixmap")?;
    // When the canvas matches the rotation square, composite behind the already
    // rotated pixels in place. Keep a separate canvas only for centered clipping.
    let in_place = (out_w, out_h) == (square_size, square_size);
    let behind = PixmapPaint {
        blend_mode: tiny_skia::BlendMode::DestinationOver,
        ..Default::default()
    };
    let mut output = opts
        .output
        .as_ref()
        .filter(|_| !in_place)
        .map(|_| new_pixmap(out_w, out_h))
        .transpose()?;
    let mut mask_frame = opts
        .mask
        .as_ref()
        .map(|_| zeroed_buffer(out_w as usize * out_h as usize))
        .transpose()?;
    let resize_transform = Transform::from_scale(
        paint.geometry.video_resize.0 as f32 / video_w as f32,
        paint.geometry.video_resize.1 as f32 / video_h as f32,
    )
    .post_translate(
        -(paint.geometry.crop_offset.0 as f32),
        -(paint.geometry.crop_offset.1 as f32),
    );
    let resize_paint = crate::util::bilinear_paint();
    let rotation_paint = match opts.rotation_filter {
        RotationFilter::Bilinear => crate::util::bilinear_paint(),
        RotationFilter::Nearest => PixmapPaint::default(),
    };
    let offset_x = (out_w as i32 - square_size as i32) / 2;
    let offset_y = (out_h as i32 - square_size as i32) / 2;
    let mut count = 0;
    let mut last_progress_report = Instant::now();
    report_progress(progress_tx, ProcessingStage::Encoding, 0, total)?;
    while let Ok(buf) = frame_rx.recv() {
        progress_tx.cancel.check()?;
        let angle = extractor.compute_frame_rotation(&buf, video_w, video_h);
        if let Some(source) = &mut source {
            expand_rgb(&buf, source.data_mut());
            cropped.fill(Color::TRANSPARENT);
            cropped.draw_pixmap(0, 0, source.as_ref(), &resize_paint, resize_transform, None);
        } else {
            let x = crop_x as usize * 3;
            let width = crop_w as usize * 3;
            for (row, dst) in buf
                .chunks_exact(video_w as usize * 3)
                .skip(crop_y as usize)
                .zip(cropped.data_mut().chunks_exact_mut(crop_w as usize * 4))
            {
                expand_rgb(&row[x..x + width], dst);
            }
        }
        cropped.apply_mask(&alpha);
        rotated.fill(Color::TRANSPARENT);
        let transform = Transform::from_rotate(angle as f32)
            .pre_translate(-(crop_w as f32) / 2.0, -(crop_h as f32) / 2.0)
            .post_translate(square_size as f32 / 2.0, square_size as f32 / 2.0);
        rotated.draw_pixmap(0, 0, cropped.as_ref(), &rotation_paint, transform, None);
        if let Some(mask_frame) = &mut mask_frame {
            // Read only the visible alpha channel. Outside the square the reusable
            // gray buffer stays black. Keep the original square sampling coordinates.
            let src_x = (-offset_x).max(0) as usize;
            let dst_x = offset_x.max(0) as usize;
            let width = square_size.min(out_w) as usize;
            for (src, dst) in rotated
                .data()
                .as_chunks::<4>()
                .0
                .chunks_exact(square_size as usize)
                .skip((-offset_y).max(0) as usize)
                .zip(
                    mask_frame
                        .chunks_exact_mut(out_w as usize)
                        .skip(offset_y.max(0) as usize),
                )
            {
                for (pixel, mask) in src[src_x..src_x + width]
                    .iter()
                    .zip(&mut dst[dst_x..dst_x + width])
                {
                    *mask = pixel[3];
                }
            }
        }
        if let Some(output) = &mut output {
            output.data_mut().copy_from_slice(paint.background.data());
            // Negative offsets are intentional: tiny-skia clips the layer.
            output.draw_pixmap(
                offset_x,
                offset_y,
                rotated.as_ref(),
                &PixmapPaint::default(),
                Transform::identity(),
                None,
            );
        } else if opts.output.is_some() {
            rotated.draw_pixmap(
                0,
                0,
                paint.background.as_ref(),
                &behind,
                Transform::identity(),
                None,
            );
        }
        let write_result = writers.iter_mut().try_for_each(|(writer, mask)| {
            let data = if *mask {
                mask_frame.as_deref().expect("mask output has a buffer")
            } else {
                output.as_ref().unwrap_or(&rotated).data()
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
    let paint = PaintMsg::from_video_info(
        video_info.height,
        video_info.width,
        opts.output_height(),
        opts.cover.as_deref(),
        opts.circle_crop,
        opts.auto_crop,
        opts.display_all,
    )?;
    let encoder = opts.resolved_encoder(&video_info.codec, progress_tx.cancel);
    run_pipeline(
        opts,
        &RotationDataExtractor::for_version(opts.rotation_version),
        video_info,
        &paint,
        fps,
        encoder.as_deref(),
        progress_tx,
    )
}
