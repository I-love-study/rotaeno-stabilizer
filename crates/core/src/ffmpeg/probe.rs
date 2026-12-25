//! ffmpeg-sidecar discovers ffprobe but does not expose stream metadata.
use super::find_ffprobe;
use anyhow::{Context, Result, anyhow};
use serde::Deserialize;
#[cfg(windows)]
use std::os::windows::process::CommandExt;
use std::{
    path::{Path, PathBuf},
    process::Command,
};

/// Video information obtained from ffprobe
#[derive(Debug, Clone)]
pub struct VideoInfo {
    pub path: PathBuf,
    pub fps: f64,
    pub width: i32,
    pub height: i32,
    pub duration: f64,
    /// Video offset relative to the container start, as normalized by FFmpeg.
    pub start_time: f64,
    pub codec: String,
    pub size: (i32, i32),
}

#[derive(Debug, Deserialize)]
struct FFProbeOutput {
    streams: Vec<FFProbeStream>,
    #[serde(default)]
    format: FFProbeFormat,
}

#[derive(Debug, Default, Deserialize)]
struct FFProbeFormat {
    #[serde(default)]
    duration: String,
    #[serde(default)]
    start_time: String,
}

#[derive(Debug, Deserialize)]
struct FFProbeStream {
    codec_type: String,
    #[serde(default)]
    codec_name: String,
    #[serde(default)]
    width: i32,
    #[serde(default)]
    height: i32,
    #[serde(default)]
    duration: String,
    #[serde(default)]
    nb_frames: String,
    #[serde(default)]
    start_time: String,
    #[serde(default)]
    tags: std::collections::HashMap<String, String>,
    #[serde(default)]
    avg_frame_rate: String,
    #[serde(default)]
    r_frame_rate: String,
    #[serde(default)]
    side_data_list: Option<Vec<SideData>>,
}

#[derive(Debug, Deserialize)]
struct SideData {
    #[serde(default)]
    rotation: f64,
}

impl VideoInfo {
    /// Probe a video file to get its information using ffprobe
    pub fn probe<P: AsRef<Path>>(path: P) -> Result<Self> {
        let path = path.as_ref().to_path_buf();
        let ffprobe = find_ffprobe();

        let mut cmd = Command::new(&ffprobe);
        cmd.args([
            "-v",
            "error",
            "-print_format",
            "json",
            "-show_streams",
            "-show_format",
        ]);
        cmd.arg(&path);

        #[cfg(windows)]
        cmd.creation_flags(0x08000000); // CREATE_NO_WINDOW

        let output = cmd
            .output()
            .with_context(|| format!("Failed to run ffprobe on {:?}", path))?;

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            return Err(anyhow!("ffprobe failed: {}", stderr));
        }

        let probe: FFProbeOutput =
            serde_json::from_slice(&output.stdout).context("Failed to parse ffprobe output")?;

        let video_stream = probe
            .streams
            .iter()
            .find(|s| s.codec_type == "video")
            .ok_or_else(|| anyhow!("No video stream found in {:?}", path))?;

        let stream_start = video_stream.start_time.parse::<f64>().unwrap_or(0.0);
        let container_start = probe.format.start_time.parse::<f64>().unwrap_or(0.0);
        let start_time = (stream_start - container_start).max(0.0);
        let duration: f64 = video_stream
            .duration
            .parse()
            .ok()
            .filter(|d: &f64| d.is_finite() && *d > 0.0)
            .or_else(|| {
                video_stream
                    .tags
                    .get("DURATION")
                    .and_then(|d| parse_duration(d))
                    .map(|end| end - stream_start)
            })
            .or_else(|| probe.format.duration.parse().ok())
            .unwrap_or(0.0);
        let nb_frames: f64 = video_stream.nb_frames.parse().unwrap_or(0.0);

        let video_fps = parse_frame_rate(&video_stream.avg_frame_rate)
            .or_else(|| (duration > 0.0 && nb_frames > 0.0).then_some(nb_frames / duration))
            .or_else(|| parse_frame_rate(&video_stream.r_frame_rate))
            .unwrap_or(30.0);
        anyhow::ensure!(
            duration.is_finite() && duration > 0.0,
            "Cannot determine video duration: {}",
            path.display()
        );
        anyhow::ensure!(
            video_stream.width >= 8 && video_stream.height >= 8,
            "Rotation markers require a video of at least 8x8 pixels"
        );
        anyhow::ensure!(start_time.is_finite(), "Invalid video start timestamp");

        let (mut height, mut width) = (video_stream.height, video_stream.width);

        // Handle rotation metadata (90/270 degree rotation swaps width/height)
        if let Some(ref side_data) = video_stream.side_data_list
            && let Some(sd) = side_data.first()
        {
            let rot = sd.rotation.rem_euclid(360.0);
            if (rot - 90.0).abs() < 1.0 || (rot - 270.0).abs() < 1.0 {
                std::mem::swap(&mut height, &mut width);
            }
        }

        Ok(VideoInfo {
            path,
            fps: video_fps,
            width,
            height,
            duration,
            start_time,
            codec: video_stream.codec_name.clone(),
            size: (width, height),
        })
    }
}

fn parse_frame_rate(rate: &str) -> Option<f64> {
    let (num, den) = rate.split_once('/')?;
    let fps = num.parse::<f64>().ok()? / den.parse::<f64>().ok()?;
    (fps.is_finite() && fps > 0.0).then_some(fps)
}

fn parse_duration(value: &str) -> Option<f64> {
    let mut parts = value.split(':');
    let hours = parts.next()?.parse::<f64>().ok()?;
    let minutes = parts.next()?.parse::<f64>().ok()?;
    let seconds = parts.next()?.parse::<f64>().ok()?;
    Some(hours * 3600.0 + minutes * 60.0 + seconds)
}

#[cfg(test)]
mod tests {
    #[test]
    fn reads_fractional_rates_and_matroska_duration() {
        assert_eq!(
            super::parse_frame_rate("30000/1001"),
            Some(30000.0 / 1001.0)
        );
        assert_eq!(super::parse_frame_rate("0/0"), None);
        assert_eq!(super::parse_duration("00:01:02.500000000"), Some(62.5));
    }
}
