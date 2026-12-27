//! Rotation angle computation strategies.
//!
//! Defines a [`RotationComputer`] trait implemented by [`RotationV1`] and
//! [`RotationV2`], plus [`RotationDataExtractor`] which wraps the common
//! ffmpeg-based extraction logic shared by both strategies.

use anyhow::{Context, Result, anyhow};
use ffmpeg_sidecar::command::FfmpegCommand;
use log::{debug, info};
use std::ffi::OsString;
use std::io::{BufRead, Read};
use std::path::Path;

// ---------------------------------------------------------------------------
// Trait
// ---------------------------------------------------------------------------

/// Strategy for computing a rotation angle from 4 corner-pixel RGB samples
/// (12 bytes total: 3 bytes per corner × 4 corners).
pub trait RotationComputer {
    /// Compute a rotation angle (in degrees) from the raw 12-byte corner data.
    fn compute_rotation(&self, input_data: &[u8]) -> f64;
}

// ---------------------------------------------------------------------------
// V1 — Euclidean distance based (ported from python_rotaeno_stabilizer)
// ---------------------------------------------------------------------------

/// V1 rotation: measures the distance between corner colours to infer angle.
pub struct RotationV1;

impl RotationComputer for RotationV1 {
    fn compute_rotation(&self, input_data: &[u8]) -> f64 {
        let left = [
            input_data[0] as f64,
            input_data[1] as f64,
            input_data[2] as f64,
        ];
        let right = [
            input_data[3] as f64,
            input_data[4] as f64,
            input_data[5] as f64,
        ];
        let center = [
            input_data[6] as f64,
            input_data[7] as f64,
            input_data[8] as f64,
        ];
        let sample = [
            input_data[9] as f64,
            input_data[10] as f64,
            input_data[11] as f64,
        ];

        let center_dist = euclidean_distance(&center, &sample);
        let left_length = euclidean_distance(&left, &center);
        let left_dist = euclidean_distance(&left, &sample);
        let right_dist = euclidean_distance(&right, &sample);

        let dir = if left_dist < right_dist { -1.0 } else { 1.0 };
        let angle = if left_length == 0.0 {
            180.0
        } else {
            (center_dist - left_length) / left_length * 180.0 * dir + 180.0
        };

        -angle
    }
}

// ---------------------------------------------------------------------------
// V2 — Bit-encoded threshold based
// ---------------------------------------------------------------------------

/// V2 rotation: treats pixels above a threshold ( >127) as binary bits
/// and decodes the 12-bit value into an angle.
pub struct RotationV2;

impl RotationComputer for RotationV2 {
    fn compute_rotation(&self, input_data: &[u8]) -> f64 {
        let mut mul_num = 1;
        let mut color_to_degree = 0;

        for &byte in input_data.iter().rev() {
            if byte > 127 {
                color_to_degree += mul_num;
            }
            mul_num *= 2;
        }

        (color_to_degree as f64) / 4096.0 * -360.0
    }
}

// ---------------------------------------------------------------------------
// RotationDataExtractor — common ffmpeg-sidecar extraction logic
// ---------------------------------------------------------------------------

/// Extracts per-frame rotation angles from a video by running an ffmpeg
/// pipeline that crops the four corners and pipes raw pixel data back.
pub struct RotationDataExtractor {
    version: crate::RotationVersion,
}

pub(crate) struct RotationTiming {
    pub time_base: (i32, i32),
    pub first_pts: i64,
    pub last_duration: Option<i64>,
}

impl RotationDataExtractor {
    pub fn for_version(version: crate::RotationVersion) -> Self {
        Self { version }
    }

    fn corners(&self) -> Option<&'static dyn RotationComputer> {
        match self.version {
            crate::RotationVersion::V1 => Some(&RotationV1),
            crate::RotationVersion::V2 => Some(&RotationV2),
            crate::RotationVersion::Visual => None,
        }
    }

    /// Compatibility constructor. Use for_version for validated settings.
    pub fn new(version: i32) -> Self {
        Self::for_version(version.try_into().unwrap_or(crate::RotationVersion::V2))
    }

    /// Build the ffmpeg command-line arguments for corner or central square extraction.
    pub fn export_ffmpeg_cmd(
        &self,
        video_name: &Path,
        fps: Option<f64>,
        codec: Option<&str>,
    ) -> Vec<OsString> {
        // Keep the public argv export free of sidecar's default logging flags.
        let mut cmd = crate::ffmpeg::command();
        let defaults = cmd.get_args().len();
        self.configure_extraction(&mut cmd, video_name, fps, codec);
        cmd.get_args().skip(defaults).map(OsString::from).collect()
    }

    fn configure_extraction(
        &self,
        cmd: &mut FfmpegCommand,
        video_name: &Path,
        fps: Option<f64>,
        codec: Option<&str>,
    ) {
        let center = 3;
        if let Some(codec) = codec.filter(|c| !c.is_empty()) {
            cmd.codec_video(codec);
        }
        cmd.input(video_name);
        // Resample before hstack. Older FFmpeg versions can lose the final
        // frame's duration when stacking the four corner streams.
        let fps_filter = fps.map_or(String::new(), |fps| format!("fps={fps},"));
        let visual = self.corners().is_none();
        let filter = if visual {
            format!(
                r"[0:v]{fps_filter}crop=2*round(min(ih\,iw*9/16)*0.14):ow:(iw-ow)/2:(ih-oh)/2:exact=1,scale=192:192:flags=area,format=gray,showinfo=checksum=0[rotation]"
            )
        } else {
            format!(
                "[0:v]{fps_filter}showinfo=checksum=0,format=rgb24,split=4[top_left][top_right][bottom_left][bottom_right];\
             [top_left]crop=2:2:{center}:{center},scale=1:1:flags=area[top_left];\
             [top_right]crop=2:2:iw-5:{center},scale=1:1:flags=area[top_right];\
             [bottom_left]crop=2:2:{center}:ih-5,scale=1:1:flags=area[bottom_left];\
             [bottom_right]crop=2:2:iw-5:ih-5,scale=1:1:flags=area[bottom_right];\
             [top_left][top_right][bottom_left][bottom_right]hstack=inputs=4[rotation]"
            )
        };

        // Rawvideo carries no timestamps; never let the output muxer duplicate
        // or discard frames before Rust pairs them with showinfo timestamps.
        // Read the timing before hstack, which can also clear frame durations.
        cmd.filter_complex(filter)
            .map("[rotation]")
            .format("rawvideo")
            .pix_fmt(if visual { "gray" } else { "rgb24" })
            .fps_mode("passthrough")
            .output("pipe:");
    }

    /// Extract per-frame rotation data, returning `(timestamp, angle_degrees)` pairs.
    pub fn export_rotation_data(
        &self,
        video_name: &Path,
        fps: Option<f64>,
        codec: Option<&str>,
    ) -> Result<Vec<(f64, f64)>> {
        self.export_rotation_data_with_progress(video_name, fps, codec, None)
            .map(|(data, _)| data)
    }

    pub(crate) fn export_rotation_data_with_progress(
        &self,
        video_name: &Path,
        fps: Option<f64>,
        codec: Option<&str>,
        mut progress: Option<(&mut crate::processing::ProgressSink<'_>, u64)>,
    ) -> Result<(Vec<(f64, f64)>, Option<RotationTiming>)> {
        if let Some((tx, total)) = progress.as_mut() {
            crate::processing::report_progress(
                tx,
                crate::processing::ProcessingStage::Analyzing,
                0,
                *total,
            )?;
        }
        let mut ff_cmd = crate::ffmpeg::command();
        self.configure_extraction(&mut ff_cmd, video_name, fps, codec);
        debug!("Running rotation calc: {:?}", ff_cmd.get_args());

        if let Some((sink, _)) = progress.as_mut() {
            sink.command(&ff_cmd)?;
        }
        let token = progress
            .as_ref()
            .map(|(sink, _)| sink.cancel.clone())
            .unwrap_or_default();
        let child = crate::ffmpeg::spawn(&mut ff_cmd, &token)?;
        let stdout = child
            .child()
            .take_stdout()
            .ok_or_else(|| anyhow!("No stdout"))?;
        let stderr = child
            .child()
            .take_stderr()
            .context("No rotation decoder stderr")?;
        // Drain stderr while reading frames, including on long recordings.
        let log_thread = std::thread::spawn(move || -> Result<_> {
            let mut timestamps = Vec::new();
            let mut time_base: Option<(i32, i32)> = None;
            let mut first_pts = None;
            let mut stable_time_base = true;
            let mut last_duration = None;
            let mut tail = std::collections::VecDeque::new();
            for line in std::io::BufReader::new(stderr).lines() {
                let line = line?;
                if line.contains("showinfo") {
                    if let Some(value) = line.split("config in time_base:").nth(1) {
                        let (num, den) = value
                            .trim()
                            .split(',')
                            .next()
                            .context("Missing time base")?
                            .split_once('/')
                            .context("Invalid time base")?;
                        let (num, den) = (num.parse::<i32>()?, den.parse::<i32>()?);
                        anyhow::ensure!(num > 0 && den > 0, "Invalid time base");
                        if first_pts.is_some() && time_base != Some((num, den)) {
                            stable_time_base = false;
                        }
                        time_base = Some((num, den));
                    }
                    if let Some(value) = line.split(" pts:").nth(1) {
                        let pts = value
                            .split_whitespace()
                            .next()
                            .context("Missing frame timestamp")?
                            .parse::<i64>()?;
                        let (num, den) = time_base.context("Missing showinfo time base")?;
                        timestamps.push(pts as f64 * (f64::from(num) / f64::from(den)));
                        first_pts.get_or_insert(pts);
                        last_duration = line
                            .split_once(" duration:")
                            .and_then(|(_, value)| value.split_whitespace().next())
                            .and_then(|value| value.parse::<i64>().ok())
                            .filter(|duration| *duration > 0);
                    }
                }
                tail.push_back(line);
                if tail.len() > 64 {
                    tail.pop_front();
                }
            }
            Ok((
                timestamps,
                time_base.filter(|_| stable_time_base).zip(first_pts).map(
                    |(time_base, first_pts)| RotationTiming {
                        time_base,
                        first_pts,
                        last_duration,
                    },
                ),
                tail.into_iter().collect::<Vec<_>>().join("\n"),
            ))
        });
        let mut reader = std::io::BufReader::new(stdout);
        let mut results = Vec::new();
        let detector = self
            .corners()
            .is_none()
            .then(crate::visual_rotation::Detector::new);
        let mut observations = Vec::new();
        let mut frame_buf = vec![
            0;
            if detector.is_some() {
                crate::visual_rotation::SIZE
            } else {
                12
            }
        ];

        loop {
            let count = reader.read(&mut frame_buf)?;
            if count == 0 {
                break;
            }
            reader
                .read_exact(&mut frame_buf[count..])
                .context("Truncated rotation frame")?;
            let angle = if let Some(detector) = &detector {
                observations.push(detector.observe(&frame_buf));
                0.
            } else {
                self.corners().unwrap().compute_rotation(&frame_buf)
            };
            results.push((0.0, angle));
            if results.len() % 30 == 0
                && let Some((tx, total)) = progress.as_mut()
            {
                let current = results.len() as u64;
                crate::processing::report_progress(
                    tx,
                    crate::processing::ProcessingStage::Analyzing,
                    current,
                    (*total).max(current),
                )?;
            }
        }

        let status = child.wait()?;
        let (timestamps, timing, log) = log_thread
            .join()
            .map_err(|_| anyhow!("Rotation log reader panicked"))??;
        if !status.success() {
            return Err(anyhow!(
                "ffmpeg process failed for rotation calculation:\n{}",
                log
            ));
        }
        anyhow::ensure!(!results.is_empty(), "No rotation frames decoded");
        {
            anyhow::ensure!(
                timestamps.len() == results.len(),
                "Rotation frame/timestamp count mismatch: {} vs {}",
                results.len(),
                timestamps.len()
            );
            for ((timestamp, _), pts) in results.iter_mut().zip(timestamps) {
                *timestamp = pts;
            }
            anyhow::ensure!(
                results
                    .iter()
                    .all(|(pts, _)| pts.is_finite() && *pts >= 0.0),
                "Invalid source frame timestamps"
            );
            anyhow::ensure!(
                results.windows(2).all(|pair| pair[1].0 > pair[0].0),
                "Source frame timestamps must increase for VFR output"
            );
        }

        if detector.is_some() {
            token.check()?;
            anyhow::ensure!(
                crate::visual_rotation::track(&observations, &mut results),
                "No central Rotaeno square found for visual rotation (V3)"
            );
        }
        if let Some((tx, _)) = progress {
            let current = results.len() as u64;
            crate::processing::report_progress(
                tx,
                crate::processing::ProcessingStage::Analyzing,
                current,
                current,
            )?;
        }
        info!("Extracted {} rotation data points", results.len());
        Ok((results, timing))
    }

    /// Generate ffmpeg sendcmd lines from the video.
    pub fn export_cmd(
        &self,
        video_name: &Path,
        fps: f64,
        codec: Option<&str>,
    ) -> Result<Vec<String>> {
        let data = self.export_rotation_data(video_name, Some(fps), codec)?;

        Ok(rotation_commands(&data))
    }

    /// Compute rotation from a raw RGB24 frame (used by pipeline processor).
    pub fn compute_frame_rotation(&self, data: &[u8], w: u32, h: u32) -> f64 {
        let Some(computer) = self.corners() else {
            return crate::visual_rotation::single_frame(data, w as usize, h as usize);
        };
        let area = 8usize;
        let wu = w as usize;
        let hu = h as usize;

        let tl = corner_bilinear(data, wu, 0, 0, area);
        let tr = corner_bilinear(data, wu, wu.saturating_sub(area), 0, area);
        let bl = corner_bilinear(data, wu, 0, hu.saturating_sub(area), area);
        let br = corner_bilinear(
            data,
            wu,
            wu.saturating_sub(area),
            hu.saturating_sub(area),
            area,
        );

        let corner_data = [
            tl[0], tl[1], tl[2], tr[0], tr[1], tr[2], bl[0], bl[1], bl[2], br[0], br[1], br[2],
        ];

        computer.compute_rotation(&corner_data)
    }
}

/// An angle stays active until the next frame's timestamp. sendcmd parses
/// microseconds, so round down to avoid applying it to the following frame.
pub(crate) fn rotation_commands(data: &[(f64, f64)]) -> Vec<String> {
    data.iter()
        .map(|(pts, angle)| {
            let start = (pts * 1_000_000.0).floor() / 1_000_000.0;
            format!("{start:.6} rotate angle {:.12};", angle.to_radians())
        })
        .collect()
}

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

fn euclidean_distance(p1: &[f64; 3], p2: &[f64; 3]) -> f64 {
    ((p2[0] - p1[0]).powi(2) + (p2[1] - p1[1]).powi(2) + (p2[2] - p1[2]).powi(2)).sqrt()
}

/// Sample the centre 2×2 pixels of a `size×size` block using bilinear-style averaging,
/// matching ffmpeg's area average of the same RGB24 pixels.
fn corner_bilinear(data: &[u8], stride: usize, x: usize, y: usize, size: usize) -> [u8; 3] {
    let cx = x + size / 2 - 1;
    let cy = y + size / 2 - 1;

    let mut r_sum: u32 = 0;
    let mut g_sum: u32 = 0;
    let mut b_sum: u32 = 0;

    for row in cy..=cy + 1 {
        for col in cx..=cx + 1 {
            let idx = (row * stride + col) * 3;
            r_sum += data[idx] as u32;
            g_sum += data[idx + 1] as u32;
            b_sum += data[idx + 2] as u32;
        }
    }

    [
        ((r_sum + 2) / 4) as u8,
        ((g_sum + 2) / 4) as u8,
        ((b_sum + 2) / 4) as u8,
    ]
}
