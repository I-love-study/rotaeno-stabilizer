use super::Backend;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum FrameRate {
    Auto,
    Constant(f64),
    Preserve,
}

impl FrameRate {
    pub fn explicit(self) -> Option<f64> {
        match self {
            Self::Constant(rate) => Some(rate),
            _ => None,
        }
    }
    pub fn is_vfr(self) -> bool {
        self == Self::Preserve
    }

    pub fn resolve(fps: Option<f64>, vfr: bool) -> anyhow::Result<Self> {
        match (fps, vfr) {
            (None, false) => Ok(Self::Auto),
            (None, true) => Ok(Self::Preserve),
            (Some(_), true) => {
                anyhow::bail!("VFR preserves source timestamps; remove the FPS override")
            }
            (Some(rate), false) if rate.is_finite() && rate > 0.0 => Ok(Self::Constant(rate)),
            _ => anyhow::bail!("FPS must be a finite positive number"),
        }
    }

    /// For VFR this value is an estimate used only for progress and sizing.
    pub fn nominal(self, detected: f64) -> f64 {
        match self {
            Self::Constant(rate) => rate,
            _ => detected,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RotationVersion {
    V1 = 1,
    V2 = 2,
    Visual = 3,
}

impl std::fmt::Display for RotationVersion {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::V1 => f.write_str("1"),
            Self::V2 => f.write_str("2"),
            Self::Visual => f.write_str("visual"),
        }
    }
}

impl std::str::FromStr for RotationVersion {
    type Err = anyhow::Error;
    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value.trim() {
            "1" => Ok(Self::V1),
            "2" => Ok(Self::V2),
            "visual" => Ok(Self::Visual),
            _ => anyhow::bail!("Rotation version must be 1, 2 or visual"),
        }
    }
}

impl TryFrom<i32> for RotationVersion {
    type Error = anyhow::Error;
    fn try_from(version: i32) -> anyhow::Result<Self> {
        match version {
            1 => Ok(Self::V1),
            2 => Ok(Self::V2),
            _ => anyhow::bail!(
                "Numeric rotation version must be 1 or 2; use 'visual' for visual tracking"
            ),
        }
    }
}

/// Sampling mode used by the tiny-skia pipeline and libplacebo rotation hook.
#[derive(Debug, Clone, Copy, Default)]
pub enum RotationFilter {
    /// Hardware texture filtering; best quality for arbitrary angles.
    #[default]
    Bilinear,
    /// One source texel per output pixel; fastest, but can alias.
    Nearest,
}

// ---------------------------------------------------------------------------
// ProcessingOptions
// ---------------------------------------------------------------------------

/// Aggregated options for all backends.
#[derive(Debug, Clone)]
pub struct ProcessingOptions {
    pub backend: Backend,
    pub input: PathBuf,
    pub output: Option<PathBuf>,
    pub mask: Option<PathBuf>,
    pub cmd: Option<PathBuf>,
    pub cover: Option<PathBuf>,
    pub rotation_version: RotationVersion,
    pub force: bool,
    pub frame_rate: FrameRate,
    pub encoder: Option<String>,
    pub decoder: Option<String>,
    pub bitrate: Option<String>,
    /// Additional ffmpeg codec arguments (e.g. "-crf 23 -preset medium")
    pub extra_params: Option<String>,
    pub height: Option<i32>,
    pub auto_crop: bool,
    pub circle_crop: bool,
    pub display_all: bool,
    pub rotation_filter: RotationFilter,
    /// Vulkan device selector for the libplacebo backend (`auto`, index, or name).
    pub vulkan_device: String,
}

impl Default for ProcessingOptions {
    fn default() -> Self {
        Self {
            backend: Backend::default(),
            input: PathBuf::new(),
            output: None,
            mask: None,
            cmd: None,
            cover: None,
            rotation_version: RotationVersion::V2,
            force: false,
            frame_rate: FrameRate::Auto,
            encoder: None,
            decoder: None,
            bitrate: Some("8000k".into()),
            extra_params: None,
            height: None,
            auto_crop: true,
            circle_crop: true,
            display_all: true,
            rotation_filter: RotationFilter::default(),
            vulkan_device: "auto".into(),
        }
    }
}

impl ProcessingOptions {
    pub(super) fn output_height(&self) -> Option<i32> {
        self.height.filter(|height| *height > 0)
    }
    pub(super) fn resolved_encoder(
        &self,
        codec: &str,
        cancel: &crate::CancellationToken,
    ) -> Option<String> {
        self.encoder.clone().or_else(|| {
            crate::ffmpeg::auto_encoders(codec, cancel)
                .ok()?
                .into_iter()
                .next()
        })
    }

    pub fn validate(&self) -> anyhow::Result<()> {
        let rotation = self.rotation_version;
        anyhow::ensure!(
            rotation != RotationVersion::Visual || self.backend == Backend::Legacy,
            "Visual tracking requires the legacy backend"
        );
        let timing = self.frame_rate;
        if let FrameRate::Constant(rate) = timing {
            FrameRate::resolve(Some(rate), false)?;
        }
        anyhow::ensure!(
            self.backend != Backend::Pipeline || timing != FrameRate::Preserve,
            "The tiny-skia pipeline only supports CFR; disable VFR or choose legacy/libplacebo"
        );
        anyhow::ensure!(
            self.backend == Backend::Legacy || self.cmd.is_none(),
            "Rotation command export is only supported by the legacy backend"
        );
        anyhow::ensure!(
            self.backend != Backend::Libplacebo || rotation == RotationVersion::V2,
            "libplacebo hook backend currently supports RotationV2 only"
        );
        let height = self.height.unwrap_or(0);
        anyhow::ensure!(
            height >= 0,
            "Output height must be positive, or 0 for the source size"
        );
        let outputs: Vec<_> = [&self.output, &self.mask, &self.cmd]
            .into_iter()
            .flatten()
            .collect();
        anyhow::ensure!(!outputs.is_empty(), "Select at least one output");
        crate::ffmpeg::split_extra_params(self.extra_params.as_deref())?;
        let mut seen: Vec<&Path> = Vec::new();
        for path in outputs {
            anyhow::ensure!(
                !same_path(&self.input, path)?,
                "Output must not overwrite the input: {}",
                path.display()
            );
            if let Some(cover) = &self.cover {
                anyhow::ensure!(
                    !same_path(cover, path)?,
                    "Output must not overwrite the cover: {}",
                    path.display()
                );
            }
            if !self.force && path.try_exists()? {
                return Err(std::io::Error::new(
                    std::io::ErrorKind::AlreadyExists,
                    format!(
                        "Output already exists (use --force to overwrite): {}",
                        path.display()
                    ),
                )
                .into());
            }
            for previous in &seen {
                anyhow::ensure!(
                    !same_path(previous, path)?,
                    "Output paths must be distinct: {}",
                    path.display()
                );
            }
            seen.push(path);
        }
        Ok(())
    }
}

// Existing aliases (including hard links) must be compared by file identity.
pub(super) fn same_path(a: &Path, b: &Path) -> anyhow::Result<bool> {
    if a.try_exists()? && b.try_exists()? {
        return Ok(same_file::is_same_file(a, b)?);
    }
    Ok(path_identity(a)? == path_identity(b)?)
}

// Resolve the parent even when the output file has not been created yet.
pub(super) fn path_identity(path: &Path) -> anyhow::Result<PathBuf> {
    use anyhow::Context;
    let resolved = if path.try_exists()? {
        path.canonicalize()?
    } else {
        let parent = path
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or(Path::new("."));
        parent
            .canonicalize()
            .with_context(|| format!("Cannot resolve output directory: {}", parent.display()))?
            .join(
                path.file_name()
                    .context("Output path requires a file name")?,
            )
    };
    #[cfg(windows)]
    let resolved = {
        if let Some(name) = resolved.to_str() {
            PathBuf::from(name.to_lowercase())
        } else {
            // Keep unpaired UTF-16 surrogates intact rather than replacing them.
            let mut name = resolved.into_os_string();
            name.make_ascii_lowercase();
            PathBuf::from(name)
        }
    };
    Ok(resolved)
}

/// CFR uses the detected source rate unless explicitly overridden.
pub fn determine_actual_fps(fps_override: Option<f64>, video_fps: f64) -> f64 {
    fps_override.unwrap_or(video_fps)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn visual_rotation_needs_offline_analysis() {
        for backend in [Backend::Pipeline, Backend::Libplacebo] {
            let options = ProcessingOptions {
                backend,
                rotation_version: RotationVersion::Visual,
                frame_rate: FrameRate::Constant(60.),
                ..Default::default()
            };
            assert!(
                options
                    .validate()
                    .unwrap_err()
                    .to_string()
                    .contains("legacy backend")
            );
        }
    }

    #[test]
    fn invalid_timing_and_rotation_are_rejected() {
        assert!(FrameRate::resolve(Some(30.0), true).is_err());
        for rate in [0., -1., f64::INFINITY, f64::NAN] {
            assert!(FrameRate::resolve(Some(rate), false).is_err());
        }
        assert!(RotationVersion::try_from(3).is_err());
        assert!(RotationVersion::try_from(4).is_err());
        let options = ProcessingOptions {
            backend: Backend::Pipeline,
            frame_rate: FrameRate::Preserve,
            output: Some("out.mp4".into()),
            ..Default::default()
        };
        assert!(options.validate().unwrap_err().to_string().contains("CFR"));
    }
}
