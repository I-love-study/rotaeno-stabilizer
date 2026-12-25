use anyhow::{Context, Result};
use ffmpeg_sidecar::command::FfmpegCommand;
use std::path::Path;

pub(crate) fn command() -> FfmpegCommand {
    command_at(&super::find_ffmpeg())
}

pub(super) fn command_at(path: &Path) -> FfmpegCommand {
    FfmpegCommand::new_with_path(path)
}

/// Escape both the filter-option and filtergraph layers. Pass this value without
/// surrounding quotes; process arguments are passed directly, without a shell.
pub(crate) fn escape_filter_path(path: &Path) -> Result<String> {
    let value = path
        .to_str()
        .context("FFmpeg filter paths must be valid UTF-8")?;
    #[cfg(windows)]
    let normalized = value.replace('\\', "/");
    #[cfg(windows)]
    let value = normalized.as_str();
    fn escape(value: &str, special: &str) -> String {
        let mut result = String::new();
        for c in value.chars() {
            if special.contains(c) || c.is_whitespace() {
                result.push('\\');
            }
            result.push(c);
        }
        result
    }
    Ok(escape(&escape(value, "\\':"), "\\'[],;"))
}

/// Split quoted arguments without invoking a shell or expanding variables.
/// Single quotes preserve literal paths; double quotes allow escaped quotes/backslashes.
pub fn split_extra_params(params: Option<&str>) -> Result<Vec<String>> {
    // ponytail: preserve Windows backslashes; shell-words uses different Unix rules.
    let mut chars = params.unwrap_or_default().chars().peekable();
    let mut args = Vec::new();
    let mut value = String::new();
    let mut quote = None;
    let mut started = false;
    while let Some(c) = chars.next() {
        if c == '\\'
            && quote != Some('\'')
            && chars.peek().is_some_and(|next| {
                *next == '"'
                    || *next == '\\' && quote == Some('"')
                    || *next == '\'' && quote.is_none()
                    || next.is_whitespace() && quote.is_none()
            })
        {
            value.push(chars.next().unwrap());
            started = true;
        } else if Some(c) == quote {
            quote = None;
        } else if quote.is_none() && matches!(c, '\'' | '"') {
            quote = Some(c);
            started = true;
        } else if quote.is_none() && c.is_whitespace() {
            if started {
                args.push(std::mem::take(&mut value));
                started = false;
            }
        } else {
            value.push(c);
            started = true;
        }
    }
    anyhow::ensure!(quote.is_none(), "Unclosed quote in extra codec arguments");
    if started {
        args.push(value);
    }
    Ok(args)
}

/// Per-output codec and timing options shared by the FFmpeg backends.
#[allow(clippy::too_many_arguments)]
pub(crate) fn append_output_args(
    cmd: &mut FfmpegCommand,
    opts: &crate::processing::ProcessingOptions,
    path: &Path,
    label: &str,
    encoder: Option<&str>,
    fps: f64,
    duration: f64,
    audio_input: Option<usize>,
) -> Result<()> {
    cmd.map(label);
    if let Some(input) = audio_input {
        cmd.map(format!("{input}:a?")).codec_audio("copy");
    }
    if let Some(encoder) = encoder.filter(|s| !s.is_empty()) {
        cmd.codec_video(encoder);
    }
    if let Some(bitrate) = opts.bitrate.as_deref().filter(|s| !s.is_empty()) {
        cmd.args(["-b:v", bitrate]);
    }
    cmd.args(split_extra_params(opts.extra_params.as_deref())?);
    // One video stream per output. Set timing after any user codec options.
    if opts.frame_rate.is_vfr() {
        cmd.fps_mode("vfr").args(["-enc_time_base:v", "1:1000000"]);
    } else {
        // Sidecar rate() narrows to f32. Preserve fractional frame rates.
        cmd.args(["-r:v", &fps.to_string()]).fps_mode("cfr");
    }
    cmd.duration(duration.to_string())
        .pix_fmt("yuv420p")
        .output(path);
    Ok(())
}

#[cfg(test)]
mod tests {
    #[test]
    fn codec_arguments_preserve_quotes_and_windows_paths_without_expansion() {
        assert_eq!(super::split_extra_params(Some(
            r#"-metadata title="two words" -metadata comment='C:\Videos\demo' -empty "" '$HOME'"#,
        )).unwrap(), ["-metadata", "title=two words", "-metadata", r"comment=C:\Videos\demo",
            "-empty", "", "$HOME"]);
        assert_eq!(
            super::split_extra_params(Some(r"'\\server\share\video'")).unwrap(),
            [r"\\server\share\video"]
        );
        assert!(super::split_extra_params(Some("-metadata title='unfinished")).is_err());
    }

    #[cfg(unix)]
    #[test]
    fn native_input_arguments_preserve_non_utf8_paths() {
        use std::os::unix::ffi::OsStringExt;
        let path =
            std::path::PathBuf::from(std::ffi::OsString::from_vec(b"video\xff.mp4".to_vec()));
        let args = crate::rotation_calc::RotationDataExtractor::new(2)
            .export_ffmpeg_cmd(&path, None, None);
        assert_eq!(args[1], path.as_os_str());
        assert!(super::escape_filter_path(&path).is_err());
    }
}
