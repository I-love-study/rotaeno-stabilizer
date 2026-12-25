use anyhow::{Context, Result};
use rotaeno_stabilizer_core::{Backend, ProcessingOptions, RotationVersion};
use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Config {
    #[serde(default)]
    pub video: VideoConfig,
    #[serde(default)]
    pub codec: CodecConfig,
    #[serde(default)]
    pub other: OtherConfig,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VideoConfig {
    #[serde(
        default = "default_rotation_version",
        deserialize_with = "parse_rotation_version",
        serialize_with = "serialize_rotation_version"
    )]
    pub rotation_version: RotationVersion,
    #[serde(default = "default_true")]
    pub auto_crop: bool,
    #[serde(default = "default_true")]
    pub circle_crop: bool,
    #[serde(default = "default_true")]
    pub display_all: bool,
    #[serde(default)]
    pub height: i32,
    #[serde(default = "default_true")]
    pub video_output: bool,
    #[serde(default)]
    pub mask_output: bool,
    #[serde(default)]
    pub cmd_output: bool,

    #[serde(default)]
    pub backend: Option<Backend>,
    /// Compatibility with older configuration files. `backend` takes precedence.
    #[serde(default)]
    pub use_pipeline: bool,
    /// Preserve source timestamps with the legacy/libplacebo backend.
    #[serde(default)]
    pub vfr: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CodecConfig {
    #[serde(default)]
    pub encoder: String,
    #[serde(default = "default_bitrate")]
    pub bitrate: String,
    #[serde(default)]
    pub decoder: String,
    /// Additional ffmpeg codec arguments (e.g. "-crf 23 -preset medium", "-global_quality 23", "-cq 23")
    #[serde(default)]
    pub extra_params: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OtherConfig {
    #[serde(default = "default_locale")]
    pub locale: String,
    #[serde(default = "default_loglevel")]
    pub loglevel: String,
    #[serde(default = "default_true")]
    pub default_gui: bool,
    #[serde(default = "default_true")]
    pub show_warning: bool,
}

fn parse_rotation_version<'de, D: serde::Deserializer<'de>>(
    d: D,
) -> Result<RotationVersion, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Version {
        Number(i32),
        Name(String),
    }
    match Version::deserialize(d)? {
        Version::Number(n) => RotationVersion::try_from(n).map_err(serde::de::Error::custom),
        Version::Name(s) => s.parse().map_err(serde::de::Error::custom),
    }
}

fn serialize_rotation_version<S: serde::Serializer>(
    version: &RotationVersion,
    serializer: S,
) -> Result<S::Ok, S::Error> {
    serializer.serialize_str(&version.to_string())
}

fn default_rotation_version() -> RotationVersion {
    RotationVersion::V2
}
fn default_true() -> bool {
    true
}
fn default_bitrate() -> String {
    "8000k".to_string()
}
fn default_loglevel() -> String {
    "info".to_string()
}
fn default_locale() -> String {
    "zh-CN".to_string()
}

impl Default for VideoConfig {
    fn default() -> Self {
        Self {
            rotation_version: RotationVersion::V2,
            auto_crop: true,
            circle_crop: true,
            display_all: true,
            height: 0,
            video_output: true,
            mask_output: false,
            cmd_output: false,
            use_pipeline: false,
            backend: None,
            vfr: false,
        }
    }
}

impl VideoConfig {
    pub fn effective_backend(&self) -> Backend {
        self.backend.unwrap_or(if self.use_pipeline {
            Backend::Pipeline
        } else {
            Backend::Legacy
        })
    }
}

impl Default for CodecConfig {
    fn default() -> Self {
        Self {
            encoder: String::new(),
            bitrate: "8000k".to_string(),
            decoder: String::new(),
            extra_params: String::new(),
        }
    }
}

impl Default for OtherConfig {
    fn default() -> Self {
        Self {
            locale: default_locale(),
            loglevel: "info".to_string(),
            default_gui: true,
            show_warning: true,
        }
    }
}

impl Config {
    pub fn processing_options(&self) -> Result<ProcessingOptions> {
        let optional = |value: &String| (!value.is_empty()).then(|| value.clone());
        Ok(ProcessingOptions {
            backend: self.video.effective_backend(),
            rotation_version: self.video.rotation_version,
            frame_rate: rotaeno_stabilizer_core::FrameRate::resolve(None, self.video.vfr)?,
            encoder: optional(&self.codec.encoder),
            decoder: optional(&self.codec.decoder),
            bitrate: optional(&self.codec.bitrate),
            extra_params: optional(&self.codec.extra_params),
            height: Some(self.video.height),
            auto_crop: self.video.auto_crop,
            circle_crop: self.video.circle_crop,
            display_all: self.video.display_all,
            ..ProcessingOptions::default()
        })
    }
}

impl Config {
    pub fn load(config_path: &Path) -> Result<Self> {
        let content = std::fs::read_to_string(config_path)
            .with_context(|| format!("Cannot read configuration: {}", config_path.display()))?;
        toml::from_str(&content)
            .with_context(|| format!("Invalid configuration: {}", config_path.display()))
    }
}

#[cfg(test)]
mod tests {
    use super::RotationVersion;

    #[test]
    fn reports_missing_and_malformed_configuration() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("config.toml");
        let error = super::Config::load(&path).unwrap_err();
        assert_eq!(
            error.downcast_ref::<std::io::Error>().unwrap().kind(),
            std::io::ErrorKind::NotFound
        );
        std::fs::write(&path, "[video]\nheight = 'not a number'").unwrap();
        assert!(
            super::Config::load(&path)
                .unwrap_err()
                .to_string()
                .contains("Invalid configuration")
        );
        std::fs::write(&path, "[other]\ndefault_gui = false\nloglevel = 'debug'").unwrap();
        let config = super::Config::load(&path).unwrap();
        assert!(!config.other.default_gui);
        assert_eq!(config.other.loglevel, "debug");
        assert_eq!(config.video.rotation_version, RotationVersion::V2);
    }
}
