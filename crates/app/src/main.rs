use clap::Parser;
use log::info;
use rotaeno_stabilizer::i18n;
use rotaeno_stabilizer_core::processing::{
    self, Backend, ProcessingOptions, ProcessingProgress, ProcessingStage, RotationFilter,
};
use std::path::PathBuf;

#[derive(Parser, Debug)]
#[command(
    name = "rotaeno-stabilizer",
    version,
    about = "Video stabilization tool for Rotaeno game recordings"
)]
struct CliArgs {
    /// Input video file
    #[arg(short, long)]
    pub input: Option<PathBuf>,

    /// Output video file
    #[arg(short, long)]
    pub output: Option<PathBuf>,

    /// Output mask video file
    #[arg(long)]
    pub mask: Option<PathBuf>,

    /// Output rotation command file
    #[arg(long)]
    pub cmd: Option<PathBuf>,

    /// Cover/background image
    #[arg(short, long)]
    pub cover: Option<PathBuf>,

    /// Rotation version (1 or 2 for corner markers, visual for legacy square tracking)
    #[arg(long)]
    pub rotation_version: Option<processing::RotationVersion>,

    /// Force overwrite output files
    #[arg(long, default_value_t = false)]
    pub force: bool,

    /// FPS override
    #[arg(long)]
    pub fps: Option<f64>,

    /// Preserve source frame timestamps (legacy/libplacebo only; conflicts with --fps)
    #[arg(long, conflicts_with = "fps")]
    pub vfr: bool,

    /// Force CFR output even when enabled in config
    #[arg(long, conflicts_with = "vfr")]
    pub cfr: bool,

    /// Encoder
    #[arg(long)]
    pub encoder: Option<String>,

    /// Decoder
    #[arg(long)]
    pub decoder: Option<String>,

    /// Bitrate (e.g. 8000k)
    #[arg(long)]
    pub bitrate: Option<String>,

    /// Extra ffmpeg codec arguments (e.g. -crf 23 -preset medium)
    #[arg(long, allow_hyphen_values = true)]
    pub extra_params: Option<String>,

    /// Output height
    #[arg(long)]
    pub height: Option<i32>,

    /// Auto crop
    #[arg(long)]
    pub auto_crop: bool,

    /// Disable automatic 16:9 cropping
    #[arg(long, default_value_t = false)]
    pub no_auto_crop: bool,

    /// Circle crop
    #[arg(long)]
    pub circle_crop: bool,

    /// Disable circular alpha masking
    #[arg(long, default_value_t = false)]
    pub no_circle_crop: bool,

    /// Display all
    #[arg(long)]
    pub display_all: bool,

    /// Disable display-all square padding
    #[arg(long, default_value_t = false)]
    pub no_display_all: bool,

    #[arg(long = "no-warning", hide = true)]
    _no_warning: bool,

    /// Config file path
    #[arg(short = 'C', long)]
    pub config: Option<PathBuf>,

    // Existing scripts may still pass --cli.
    #[arg(long = "cli", hide = true)]
    _cli: bool,

    /// Use new tiny-skia pipeline (instead of ffmpeg sendcmd)
    #[arg(long, conflicts_with_all = ["libplacebo", "backend"])]
    pub pipeline: bool,

    /// Use FFmpeg libplacebo custom-shader hook backend (RotationV2)
    #[arg(long, conflicts_with = "backend")]
    pub libplacebo: bool,

    /// Processing backend (overrides configuration)
    #[arg(long, value_enum)]
    pub backend: Option<CliBackend>,

    /// Rotation sampling filter for the pipeline/libplacebo backend
    #[arg(long, value_enum, default_value_t = CliRotationFilter::Bilinear)]
    pub rotation_filter: CliRotationFilter,

    /// Vulkan device for libplacebo: auto, a device index, or a name substring
    #[arg(long, default_value = "auto")]
    pub vulkan_device: String,
}

#[derive(Debug, Clone, Copy, clap::ValueEnum)]
enum CliBackend {
    Legacy,
    Pipeline,
    Libplacebo,
}

impl From<CliBackend> for Backend {
    fn from(backend: CliBackend) -> Self {
        match backend {
            CliBackend::Legacy => Self::Legacy,
            CliBackend::Pipeline => Self::Pipeline,
            CliBackend::Libplacebo => Self::Libplacebo,
        }
    }
}

#[derive(Debug, Clone, Copy, clap::ValueEnum)]
enum CliRotationFilter {
    Bilinear,
    Nearest,
}

impl From<CliRotationFilter> for RotationFilter {
    fn from(filter: CliRotationFilter) -> Self {
        match filter {
            CliRotationFilter::Bilinear => Self::Bilinear,
            CliRotationFilter::Nearest => Self::Nearest,
        }
    }
}

fn main() -> anyhow::Result<()> {
    let command_line = std::env::args_os();
    #[cfg(feature = "gpui-gui")]
    let no_arguments = command_line.len() == 1;
    let args = CliArgs::parse_from(command_line);

    // Load config
    let config_path = args
        .config
        .clone()
        .unwrap_or_else(|| PathBuf::from("config.toml"));
    let config = match rotaeno_stabilizer::Config::load(&config_path) {
        Ok(config) => config,
        Err(error)
            if args.config.is_none()
                && error
                    .downcast_ref::<std::io::Error>()
                    .is_some_and(|error| error.kind() == std::io::ErrorKind::NotFound) =>
        {
            rotaeno_stabilizer::Config::default()
        }
        Err(error) => return Err(error),
    };
    env_logger::Builder::from_env(
        env_logger::Env::default().default_filter_or(&config.other.loglevel),
    )
    .format_timestamp_millis()
    .init();

    // Initialize i18n
    i18n::init(&config.other.locale);

    info!("Rotaeno Stabilizer v{}", env!("CARGO_PKG_VERSION"));

    let opts = resolve_options(&args, &config)?;
    #[cfg(feature = "gpui-gui")]
    if no_arguments && config.other.default_gui {
        let show_warning = config.other.show_warning;
        return rotaeno_stabilizer::gpui_app::run(config, opts, show_warning);
    }
    run_cli(opts)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn visual_mode_requires_its_name() {
        let args = CliArgs::try_parse_from(["app", "--rotation-version", "visual"]).unwrap();
        let opts = resolve_options(&args, &Default::default()).unwrap();
        assert_eq!(opts.rotation_version, processing::RotationVersion::Visual);
        assert_eq!(opts.rotation_version.to_string(), "visual");
        for value in ["3", "4"] {
            assert!(CliArgs::try_parse_from(["app", "--rotation-version", value]).is_err());
        }
    }

    #[test]
    fn explicit_fps_overrides_configured_vfr() {
        let mut config = rotaeno_stabilizer::Config::default();
        config.video.vfr = true;
        let args = CliArgs::parse_from(["app", "--fps", "60"]);
        let opts = resolve_options(&args, &config).unwrap();
        assert_eq!(opts.frame_rate.explicit(), Some(60.0));
        let args = CliArgs::parse_from(["app"]);
        assert!(resolve_options(&args, &config).unwrap().frame_rate.is_vfr());
    }
}

fn resolve_options(
    args: &CliArgs,
    config: &rotaeno_stabilizer::Config,
) -> anyhow::Result<ProcessingOptions> {
    let mut opts = config.processing_options()?;
    opts.backend = args
        .backend
        .map(Backend::from)
        .unwrap_or(if args.libplacebo {
            Backend::Libplacebo
        } else if args.pipeline {
            Backend::Pipeline
        } else {
            opts.backend
        });
    opts.input = args.input.clone().unwrap_or_default();
    opts.output = args.output.clone();
    opts.mask = args.mask.clone();
    opts.cmd = args.cmd.clone();
    opts.cover = args.cover.clone();
    if let Some(version) = args.rotation_version {
        opts.rotation_version = version;
    }
    opts.force = args.force;
    opts.frame_rate = rotaeno_stabilizer_core::FrameRate::resolve(
        args.fps,
        args.fps.is_none() && !args.cfr && (args.vfr || opts.frame_rate.is_vfr()),
    )?;
    opts.encoder = args.encoder.clone().or(opts.encoder);
    opts.decoder = args.decoder.clone().or(opts.decoder);
    opts.bitrate = args.bitrate.clone().or(opts.bitrate);
    opts.extra_params = args.extra_params.clone().or(opts.extra_params);
    opts.height = args.height.or(opts.height);
    opts.auto_crop = !args.no_auto_crop && (args.auto_crop || opts.auto_crop);
    opts.circle_crop = !args.no_circle_crop && (args.circle_crop || opts.circle_crop);
    opts.display_all = !args.no_display_all && (args.display_all || opts.display_all);
    opts.rotation_filter = args.rotation_filter.into();
    opts.vulkan_device = args.vulkan_device.clone();
    Ok(opts)
}

fn run_cli(mut opts: ProcessingOptions) -> anyhow::Result<()> {
    anyhow::ensure!(
        !opts.input.as_os_str().is_empty(),
        "Input video required in CLI mode"
    );
    if opts.output.is_none() && opts.mask.is_none() && opts.cmd.is_none() {
        opts.output = Some(rotaeno_stabilizer::default_video_output(&opts.input));
    }

    // CLI progress reporter
    use std::sync::mpsc;
    let (tx, rx) = mpsc::channel::<ProcessingProgress>();
    let progress_thread = std::thread::spawn(move || {
        for event in rx {
            match event {
                ProcessingProgress::Command(_)
                | ProcessingProgress::Diagnostic(_)
                | ProcessingProgress::Stats { .. }
                | ProcessingProgress::Finalizing => {}
                ProcessingProgress::Probed(info) => info!(
                    "Video: {}x{} @ {:.2}fps, duration={:.1}s",
                    info.width, info.height, info.fps, info.duration
                ),
                ProcessingProgress::Frames {
                    stage,
                    current,
                    total,
                    ..
                } => {
                    let label = match stage {
                        ProcessingStage::Preparing => "Preparing",
                        ProcessingStage::Analyzing => "Analyzing",
                        ProcessingStage::Encoding => "Encoding",
                    };
                    if total == 0 {
                        println!("{label}...");
                        continue;
                    }
                    let pct = (current as f64 / total as f64 * 100.0).min(100.0);
                    print!("\rProgress: {pct:.1}% ({current}/{total}) [{label}]");
                    use std::io::{Write, stdout};
                    stdout().flush().ok();
                }
            }
        }
    });

    let result = processing::process(&opts, tx);
    let _ = progress_thread.join();
    if let Err(error) = result {
        println!();
        return Err(error);
    }
    println!("\rProgress: 100.0% (completed)          ");
    info!("Task completed successfully!");
    Ok(())
}
