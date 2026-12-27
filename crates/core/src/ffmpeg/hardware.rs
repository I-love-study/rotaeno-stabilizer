//! FFmpeg capabilities, Vulkan selection, and codec availability probes.
use super::{CancellationToken, command::command_at};
use super::{capture, execution::run_ok, find_ffmpeg};
use anyhow::{Context, Result, anyhow};
use std::path::{Path, PathBuf};
use std::process::Output;
use std::sync::OnceLock;
use std::time::Duration;

/// Minimum FFmpeg major version which includes the libplacebo filter.
pub const MIN_LIBPLACEBO_FFMPEG_MAJOR: u32 = 5;

/// A Vulkan device configuration that has passed a real RGBA/libplacebo probe.
#[derive(Debug, Clone)]
pub struct VulkanDevice {
    pub init_arg: String,
    pub description: String,
}

/// Check the FFmpeg features required by the libplacebo hook backend.
///
/// The numeric version is only a helpful lower bound. Capability checks are
/// authoritative because FFmpeg builds can disable Vulkan/libplacebo even
/// when their version is new enough.
pub fn require_libplacebo_support() -> Result<()> {
    let ffmpeg = find_ffmpeg();
    let version = ffmpeg_sidecar::version::ffmpeg_version_with_path(&ffmpeg)?;
    let version_text = format!("ffmpeg version {version}");
    if let Some(major) = parse_ffmpeg_major(&version_text)
        && major < MIN_LIBPLACEBO_FFMPEG_MAJOR
    {
        return Err(anyhow!(
            "libplacebo backend requires FFmpeg >= {}.0, found {}",
            MIN_LIBPLACEBO_FFMPEG_MAJOR,
            version_text.lines().next().unwrap_or("unknown version")
        ));
    }

    let filters = run_ffmpeg_binary(&ffmpeg, &["-hide_banner", "-filters"])?;
    let filter_text = combined_output(&filters);
    let help = run_ffmpeg_binary(&ffmpeg, &["-hide_banner", "-h", "filter=libplacebo"])?;
    let help_text = combined_output(&help);
    let hwaccels = run_ffmpeg_binary(&ffmpeg, &["-hide_banner", "-hwaccels"])?;
    let hwaccel_text = combined_output(&hwaccels);

    let mut missing = Vec::new();
    if !filter_text
        .lines()
        .any(|line| line.split_whitespace().any(|field| field == "libplacebo"))
    {
        missing.push("libplacebo filter");
    }
    if !help_text.contains("custom_shader_path") {
        missing.push("libplacebo custom_shader_path");
    }
    if !hwaccel_text.lines().any(|line| line.trim() == "vulkan") {
        missing.push("Vulkan hwaccel");
    }

    if missing.is_empty() {
        Ok(())
    } else {
        Err(anyhow!(
            "FFmpeg lacks required libplacebo capabilities: {}. ".to_string()
                + &missing.join(", ")
                + "; use a build with Vulkan, libshaderc, and libplacebo enabled"
        ))
    }
}

/// Select a Vulkan device by probing the exact RGBA/libplacebo path used by
/// the backend. `auto` prefers a discrete GPU, then falls back to integrated
/// GPUs and Intel's linear-image compatibility mode when needed.
pub fn select_vulkan_device(selector: &str) -> Result<VulkanDevice> {
    select_vulkan_device_for_job(selector, &Default::default())
}

pub(crate) fn select_vulkan_device_for_job(
    selector: &str,
    cancel: &CancellationToken,
) -> Result<VulkanDevice> {
    cancel.check()?;
    let selector = selector.trim();
    let candidates = if selector.is_empty() || selector.eq_ignore_ascii_case("auto") {
        let mut devices = list_vulkan_devices();
        if devices.is_empty() {
            devices.push(("0".to_string(), "Vulkan device 0".to_string()));
        }
        devices.sort_by_key(|(_, name)| if is_likely_discrete(name) { 0 } else { 1 });
        devices
    } else {
        vec![(selector.to_string(), format!("Vulkan device {selector}"))]
    };

    let ffmpeg = find_ffmpeg();
    let mut failures = Vec::new();
    for (device, description) in candidates {
        let base = format!("vulkan=vk:{device}");
        if probe_vulkan_rgba(&ffmpeg, &base, cancel) {
            return Ok(VulkanDevice {
                init_arg: base,
                description,
            });
        }

        let linear = format!("{base},linear_images=1");
        if probe_vulkan_rgba(&ffmpeg, &linear, cancel) {
            return Ok(VulkanDevice {
                init_arg: linear,
                description: format!("{description} (linear_images=1)"),
            });
        }
        failures.push(device);
    }

    Err(anyhow!(
        "no Vulkan device passed the RGBA/libplacebo probe; tested device selectors: {}",
        failures.join(", ")
    ))
}

fn run_ffmpeg_binary(ffmpeg: &Path, args: &[&str]) -> Result<Output> {
    capture(command_at(ffmpeg).args(args))
        .with_context(|| format!("failed to execute {}", ffmpeg.display()))
}

fn combined_output(output: &Output) -> String {
    let mut text = String::from_utf8_lossy(&output.stdout).into_owned();
    text.push_str(&String::from_utf8_lossy(&output.stderr));
    text
}

fn parse_ffmpeg_major(text: &str) -> Option<u32> {
    let first_line = text.lines().next()?;
    let version = first_line
        .strip_prefix("ffmpeg version ")?
        .split_whitespace()
        .next()?;
    version
        .trim_start_matches('n')
        .split('.')
        .next()?
        .parse()
        .ok()
}

fn list_vulkan_devices() -> Vec<(String, String)> {
    let ffmpeg = find_ffmpeg();
    let args = [
        "-hide_banner",
        "-loglevel",
        "verbose",
        "-nostdin",
        "-init_hw_device",
        "vulkan=probe:0",
        "-f",
        "lavfi",
        "-i",
        "color=s=2x2:d=0.01",
        "-frames:v",
        "1",
        "-f",
        "null",
        "-",
    ];
    let output = match run_ffmpeg_binary(&ffmpeg, &args) {
        Ok(output) => output,
        Err(_) => return Vec::new(),
    };
    parse_vulkan_listing(&combined_output(&output))
}

fn parse_vulkan_listing(text: &str) -> Vec<(String, String)> {
    let mut in_listing = false;
    let mut devices = Vec::new();
    for line in text.lines() {
        if line.contains("GPU listing:") {
            in_listing = true;
            continue;
        }
        if !in_listing {
            continue;
        }
        // ffmpeg-sidecar enables level+info, so a component prefix can be
        // followed by a separate [verbose] prefix even at -loglevel verbose.
        let mut line = line.trim_start();
        while let Some((_, rest)) = line.strip_prefix('[').and_then(|s| s.split_once(']')) {
            line = rest.trim_start();
        }
        let Some((index, name)) = line.split_once(':') else {
            continue;
        };
        if index.parse::<u32>().is_err() {
            continue;
        }
        let name = name
            .split_once(" (0x")
            .map_or(name, |(name, _)| name)
            .trim();
        if !name.is_empty() {
            devices.push((index.to_string(), name.to_string()));
        }
    }
    devices
}

fn is_likely_discrete(name: &str) -> bool {
    let name = name.to_ascii_lowercase();
    name.contains("nvidia")
        || name.contains("geforce")
        || name.contains("radeon")
        || name.contains("amd")
        || name.contains("arc")
}

fn probe_vulkan_rgba(ffmpeg: &Path, init_arg: &str, cancel: &CancellationToken) -> bool {
    run_ok(
        command_at(ffmpeg).args([
            "-hide_banner",
            "-loglevel",
            "error",
            "-nostdin",
            "-init_hw_device",
            init_arg,
            "-f",
            "lavfi",
            "-i",
            "color=s=64x64:d=0.04",
            "-vf",
            "hwupload,libplacebo=format=rgba",
            "-frames:v",
            "1",
            "-f",
            "null",
            "-",
        ]),
        Duration::from_secs(20),
        cancel,
    )
}

// ============================================================================
// Codec database & hardware test
// ============================================================================

/// Full video encoder/decoder lists parsed from `ffmpeg -encoders` / `-decoders`,
/// cached once so searches and hardware tests don't respawn ffmpeg for the list.
pub struct CodecDb {
    pub encoders: Vec<String>,
    pub decoders: Vec<String>,
}

static CODEC_DB: OnceLock<CodecDb> = OnceLock::new();

/// Parse and cache the codec lists. Cheap and idempotent; call from a
/// background thread at startup so the first keystroke in the UI is instant.
pub fn refresh_codec_db() {
    static LOAD: std::sync::Mutex<()> = std::sync::Mutex::new(());
    if CODEC_DB.get().is_some() {
        return;
    }
    let _lock = LOAD.lock().unwrap_or_else(|e| e.into_inner());
    if CODEC_DB.get().is_some() {
        return;
    }
    let db = CodecDb {
        encoders: parse_codec_list("-encoders"),
        decoders: parse_codec_list("-decoders"),
    };
    // A missing or temporarily inaccessible binary must not poison the cache.
    if !db.encoders.is_empty() && !db.decoders.is_empty() {
        let _ = CODEC_DB.set(db);
    }
}

fn parse_codec_list(flag: &str) -> Vec<String> {
    let Ok(output) = run_ffmpeg_binary(&find_ffmpeg(), &["-hide_banner", flag]) else {
        return Vec::new();
    };
    if !output.status.success() {
        return Vec::new();
    }
    let text = String::from_utf8_lossy(&output.stdout);

    // " V....D <name>  description" — first token after the flags is the codec name.
    text.lines()
        .filter_map(|line| {
            let line = line.trim();
            if line.len() > 8 && line.as_bytes()[0] == b'V' {
                line.split_whitespace()
                    .nth(1)
                    .filter(|name| *name != "=")
                    .map(str::to_string)
            } else {
                None
            }
        })
        .collect()
}

fn suggestions(list: &[String], filter: &str, limit: usize) -> Vec<String> {
    let f = filter.trim().to_lowercase();
    if f.is_empty() {
        return list.iter().take(limit).cloned().collect();
    }
    let mut out: Vec<String> = Vec::new();
    out.extend(
        list.iter()
            .filter(|n| n.to_lowercase().starts_with(&f))
            .take(limit)
            .cloned(),
    );
    out.extend(
        list.iter()
            .filter(|n| {
                let n = n.to_lowercase();
                !n.starts_with(&f) && n.contains(&f)
            })
            .take(limit.saturating_sub(out.len()))
            .cloned(),
    );
    out.truncate(limit);
    out
}

/// Search suggestions for the encoder input (typed text → matching ffmpeg encoders).
pub fn encoder_suggestions(filter: &str, limit: usize) -> Vec<String> {
    match CODEC_DB.get() {
        Some(db) => suggestions(&db.encoders, filter, limit),
        None => Vec::new(),
    }
}

/// Search suggestions for the decoder input.
pub fn decoder_suggestions(filter: &str, limit: usize) -> Vec<String> {
    match CODEC_DB.get() {
        Some(db) => suggestions(&db.decoders, filter, limit),
        None => Vec::new(),
    }
}

/// Hardware-acceleration family names (the suffixes the HW table is interested in).
fn is_hardware_codec(name: &str) -> bool {
    let n = name.to_lowercase();
    [
        "qsv",
        "nvenc",
        "cuda",
        "cuvid",
        "nvdec",
        "amf",
        "vaapi",
        "dxva",
        "videotoolbox",
        "vulkan",
        "d3d12",
        "_mf",
    ]
    .iter()
    .any(|k| n.contains(k))
}

/// Vendor / format / kind i18n keys for the HW table "Note" column.
/// Returns (vendor-key, format-key, kind-key).
pub fn codec_note_keys(name: &str, is_encoder: bool) -> (&'static str, &'static str, &'static str) {
    let n = name.to_lowercase();
    let vendor = if n.contains("nvenc") || n.contains("cuvid") || n.contains("nvdec") {
        "vendor-nvidia"
    } else if n.contains("qsv") {
        "vendor-intel"
    } else if n.contains("amf") {
        "vendor-amd"
    } else if n.contains("videotoolbox") {
        "vendor-apple"
    } else if n.contains("vaapi") {
        "vendor-vaapi"
    } else if n.contains("vulkan") {
        "vendor-vulkan"
    } else if n.contains("d3d12") || n.contains("dxva") || n.ends_with("_mf") {
        "vendor-microsoft"
    } else {
        "vendor-cpu"
    };
    let format = if n.starts_with("h264") || n.contains("libx264") {
        "format-h264"
    } else if n.starts_with("hevc") || n.contains("libx265") {
        "format-hevc"
    } else if n.starts_with("av1")
        || n.contains("svtav1")
        || n.contains("libaom")
        || n.contains("rav1e")
    {
        "format-av1"
    } else if n.starts_with("vp9") {
        "format-vp9"
    } else if n.starts_with("vp8") {
        "format-vp8"
    } else if n.starts_with("mpeg2") {
        "format-mpeg2"
    } else if n.starts_with("mpeg4") {
        "format-mpeg4"
    } else if n.starts_with("mjpeg") {
        "format-mjpeg"
    } else if n.starts_with("vc1") {
        "format-vc1"
    } else if n.starts_with("prores") {
        "format-prores"
    } else {
        "format-other"
    };
    let kind = if vendor == "vendor-cpu" {
        if is_encoder {
            "kind-sw-encode"
        } else {
            "kind-sw-decode"
        }
    } else if is_encoder {
        "kind-hw-encode"
    } else {
        "kind-hw-decode"
    };
    (vendor, format, kind)
}

/// Result of the hardware test: codec names that actually work on this machine.
#[derive(Debug, Default, Clone)]
pub struct HwTestResult {
    pub encoders: Vec<String>,
    pub decoders: Vec<String>,
}

/// Encode one 64x64 frame with the given encoder — the "does it really work here?" test.
pub fn encoder_works(encoder: &str) -> bool {
    check_encoder(encoder, &Default::default())
}
fn check_encoder(encoder: &str, cancel: &CancellationToken) -> bool {
    run_ok(
        crate::ffmpeg::command()
            .hide_banner()
            .overwrite()
            .format("lavfi")
            .input("nullsrc=s=64x64")
            .frames(1)
            .codec_video(encoder)
            .format("null")
            .output("-"),
        Duration::from_secs(20),
        cancel,
    )
}

/// Decode one frame of `sample` with the given decoder.
pub fn decoder_works(decoder: &str, sample: &Path) -> bool {
    check_decoder(decoder, sample, &Default::default())
}
fn check_decoder(decoder: &str, sample: &Path, cancel: &CancellationToken) -> bool {
    run_ok(
        crate::ffmpeg::command()
            .hide_banner()
            .overwrite()
            .codec_video(decoder)
            .input(sample)
            .frames(1)
            .format("null")
            .output("-"),
        Duration::from_secs(20),
        cancel,
    )
}

/// Test a list of items in parallel (bounded by CPU count), keeping the ones that pass.
fn test_in_parallel(items: &[String], test: impl Fn(&str) -> bool + Send + Sync) -> Vec<String> {
    let n = std::thread::available_parallelism()
        .map(|v| v.get())
        .unwrap_or(4)
        .min(8);
    let chunk = items.len().div_ceil(n).max(1);
    std::thread::scope(|scope| {
        let workers: Vec<_> = items
            .chunks(chunk)
            .map(|part| {
                scope.spawn(|| part.iter().filter(|s| test(s)).cloned().collect::<Vec<_>>())
            })
            .collect();
        workers
            .into_iter()
            .flat_map(|worker| worker.join().expect("Codec probe worker panicked"))
            .collect()
    })
}

/// Extract the codec family (h264 / hevc / av1 / …) from a codec name.
fn codec_family(name: &str) -> String {
    let n = name.trim().to_lowercase();
    for fmt in [
        "h264", "hevc", "av1", "vp9", "vp8", "mpeg2", "mpeg4", "mjpeg", "vc1",
    ] {
        if n.starts_with(fmt) || n.contains(fmt) {
            return fmt.to_string();
        }
    }
    n.split(['_', '-']).next().unwrap_or(&n).to_string()
}

/// Encode a tiny sample file in `family` (e.g. "hevc"), so decoders can be
/// verified against a real stream. Falls back to software encoders of the family.
fn make_sample(
    encoders: &[String],
    family: &str,
    dir: &Path,
    cancel: &CancellationToken,
) -> Option<PathBuf> {
    let fallback: &[&str] = match family {
        "h264" => &["libx264", "h264"],
        "hevc" => &["libx265", "hevc"],
        "av1" => &["libsvtav1", "libaom-av1", "rav1e"],
        _ => &[],
    };
    let candidates = encoders
        .iter()
        .map(String::as_str)
        .chain(fallback.iter().copied());
    for enc in candidates {
        let out = dir.join(format!("sample_{}.mp4", enc.replace([':', '/', '\\'], "_")));
        let mut cmd = crate::ffmpeg::command();
        cmd.hide_banner()
            .overwrite()
            .format("lavfi")
            .input("testsrc2=s=64x64:r=10")
            .duration("0.2")
            .codec_video(enc)
            .output(&out);
        if run_ok(&mut cmd, Duration::from_secs(20), cancel) && out.exists() {
            return Some(out);
        }
        let _ = std::fs::remove_file(&out);
    }
    None
}

fn hardware_candidates(codecs: &[String], codec: &str) -> Vec<String> {
    let needle = codec.trim().to_lowercase();
    codecs
        .iter()
        .filter(|n| is_hardware_codec(n) && n.to_lowercase().contains(&needle))
        .cloned()
        .collect()
}

fn sort_hardware_codecs(codecs: &mut [String]) {
    let prefer = |name: &str| {
        if name.contains("nvenc") || name.contains("cuvid") {
            0
        } else if name.contains("qsv") {
            1
        } else if name.contains("amf") {
            2
        } else {
            3
        }
    };
    codecs.sort_by(|a, b| prefer(a).cmp(&prefer(b)).then(a.cmp(b)));
}

// Serialize automatic probes so concurrent jobs share the same GPU test.
// Explicit hardware tests bypass the cache and refresh subsequent selections.
#[derive(Default)]
struct CachedHardware {
    encoders: Option<Vec<String>>,
    decoders: Option<Vec<String>>,
}

fn probe(
    codec: &str,
    decode: bool,
    refresh: bool,
    cancel: &CancellationToken,
) -> Result<HwTestResult> {
    use std::{
        collections::HashMap,
        sync::{Arc, Mutex},
    };
    type ProbeCache = Mutex<HashMap<String, Arc<Mutex<CachedHardware>>>>;
    static CACHE: OnceLock<ProbeCache> = OnceLock::new();
    let key = codec.trim().to_ascii_lowercase();
    anyhow::ensure!(!key.is_empty(), "Missing codec name");
    let slot = CACHE
        .get_or_init(Default::default)
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .entry(key.clone())
        .or_default()
        .clone();
    let mut entry = loop {
        cancel.check()?;
        match slot.try_lock() {
            Ok(entry) => break entry,
            Err(std::sync::TryLockError::Poisoned(e)) => break e.into_inner(),
            Err(_) => std::thread::sleep(Duration::from_millis(50)),
        }
    };
    if refresh || entry.encoders.is_none() {
        entry.encoders = Some(probe_encoders(&key, cancel)?);
        entry.decoders = None;
    }
    let encoders = entry.encoders.clone().unwrap_or_default();
    if decode && entry.decoders.is_none() {
        entry.decoders = Some(probe_decoders(&key, &encoders, cancel)?);
    }
    Ok(HwTestResult {
        encoders,
        decoders: entry.decoders.clone().unwrap_or_default(),
    })
}

pub(crate) fn auto_encoders(codec: &str, cancel: &CancellationToken) -> Result<Vec<String>> {
    Ok(probe(codec, false, false, cancel)?.encoders)
}

pub(crate) fn auto_hardware(codec: &str, cancel: &CancellationToken) -> Result<HwTestResult> {
    probe(codec, true, false, cancel)
}

pub fn test_hardware_encoders(codec: &str) -> Result<Vec<String>> {
    Ok(probe(codec, false, true, &Default::default())?.encoders)
}

fn probe_encoders(codec: &str, cancel: &CancellationToken) -> Result<Vec<String>> {
    refresh_codec_db();
    let db = CODEC_DB.get().context("codec database unavailable")?;
    let mut encoders = test_in_parallel(&hardware_candidates(&db.encoders, codec), |e| {
        check_encoder(e, cancel)
    });
    cancel.check()?;
    sort_hardware_codecs(&mut encoders);
    Ok(encoders)
}

/// Find hardware codecs and confirm them against a real one-frame sample.
pub fn test_hardware_acceleration(codec: &str) -> Result<HwTestResult> {
    probe(codec, true, true, &Default::default())
}

fn probe_decoders(
    codec: &str,
    encoders: &[String],
    cancel: &CancellationToken,
) -> Result<Vec<String>> {
    let db = CODEC_DB.get().context("codec database unavailable")?;
    let dec_candidates = hardware_candidates(&db.decoders, codec);
    let mut decoders = Vec::new();
    if !dec_candidates.is_empty() {
        let tmp = tempfile::tempdir().context("failed to create temp dir for codec test")?;
        if let Some(sample) = make_sample(encoders, &codec_family(codec), tmp.path(), cancel) {
            decoders = test_in_parallel(&dec_candidates, |d| check_decoder(d, &sample, cancel));
        }
    }
    cancel.check()?;
    sort_hardware_codecs(&mut decoders);
    Ok(decoders)
}

/// Verify a single decoder with a real one-frame decode (used by the codec
/// selector's status line). Generates a tiny sample in the decoder's family first.
pub fn decoder_works_with_sample(decoder: &str) -> bool {
    let Ok(tmp) = tempfile::tempdir() else {
        return false;
    };
    match make_sample(&[], &codec_family(decoder), tmp.path(), &Default::default()) {
        Some(sample) => decoder_works(decoder, &sample),
        None => false,
    }
}

#[cfg(test)]
mod tests {
    use super::{parse_ffmpeg_major, parse_vulkan_listing};

    #[test]
    fn parses_ffmpeg_release_and_git_versions() {
        assert_eq!(
            parse_ffmpeg_major("ffmpeg version 6.1.1 Copyright"),
            Some(6)
        );
        assert_eq!(
            parse_ffmpeg_major("ffmpeg version n7.0-dev Copyright"),
            Some(7)
        );
        assert_eq!(parse_ffmpeg_major("ffmpeg version git-unknown"), None);
    }

    #[test]
    fn parses_sidecar_vulkan_log_levels() {
        let text = "[Vulkan @ 123] [verbose] GPU listing:\n\
                    [Vulkan @ 123] [verbose]     0: Intel UHD (integrated) (0x9a60)\n\
                    [Vulkan @ 123] [verbose]     1: NVIDIA RTX (discrete) (0x2560)\n\
                    [Vulkan @ 123] [verbose] Device 0 selected: Intel UHD";
        assert_eq!(
            parse_vulkan_listing(text),
            vec![
                ("0".to_string(), "Intel UHD (integrated)".to_string()),
                ("1".to_string(), "NVIDIA RTX (discrete)".to_string()),
            ]
        );
    }

    #[test]
    fn parses_prefixed_vulkan_gpu_listing() {
        let text = "[Vulkan @ 123] GPU listing:\n[ V ]     0: Intel UHD (integrated) (0x1234)\n[Vulkan @ 123]     1: NVIDIA RTX (discrete) (0x5678)";
        assert_eq!(
            parse_vulkan_listing(text),
            vec![
                ("0".to_string(), "Intel UHD (integrated)".to_string()),
                ("1".to_string(), "NVIDIA RTX (discrete)".to_string()),
            ]
        );
    }
}
