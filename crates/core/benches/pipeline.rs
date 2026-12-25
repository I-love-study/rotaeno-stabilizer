//! End-to-end CFR benchmark, including FFmpeg startup, pipes and encoding.
use rotaeno_stabilizer_core::{Backend, ProcessingOptions, run};
use std::{process::Command, time::Instant};

fn main() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let input = dir.path().join("source.mp4");
    let status = Command::new(rotaeno_stabilizer_core::ffmpeg::find_ffmpeg())
        .args([
            "-v",
            "error",
            "-f",
            "lavfi",
            "-i",
            "testsrc2=size=1280x720:rate=30:duration=2",
            "-c:v",
            "libx264",
            "-preset",
            "ultrafast",
        ])
        .arg(&input)
        .status()?;
    anyhow::ensure!(status.success(), "Cannot generate benchmark input");
    for (video, mask) in [(true, false), (false, true), (true, true)] {
        let opts = ProcessingOptions {
            backend: Backend::Pipeline,
            input: input.clone(),
            output: video.then(|| dir.path().join("video.mp4")),
            mask: mask.then(|| dir.path().join("mask.mp4")),
            encoder: Some("libx264".into()),
            extra_params: Some("-preset ultrafast -threads 4".into()),
            force: true,
            ..Default::default()
        };
        let mut times = Vec::new();
        for i in 0..4 {
            let start = Instant::now();
            let report = run(&opts)?;
            anyhow::ensure!(
                report.frames_processed == Some(60),
                "Unexpected frame count"
            );
            if i > 0 {
                times.push(start.elapsed());
            }
        }
        times.sort();
        println!(
            "video={video} mask={mask}: median {:.2} fps ({:?} per 60 frames)",
            60. / times[1].as_secs_f64(),
            times[1]
        );
    }
    Ok(())
}
