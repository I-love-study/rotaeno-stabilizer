use crate::{Backend, ProcessingOptions, ProcessingStage};

/// Estimates overall completion. 100% is reserved for successful output publication.
pub struct ProgressTracker {
    stage_started: std::time::Instant,
    speed_fps: Option<f64>,
    stage: ProcessingStage,
    frames: Option<(u64, u64)>,
    percent: Option<f64>,
    analysis_share: f64,
}

impl ProgressTracker {
    pub fn new(options: &ProcessingOptions) -> Self {
        let analysis_share = match options.backend {
            Backend::Legacy if options.output.is_some() || options.mask.is_some() => 40.0,
            Backend::Legacy => 100.0,
            _ => 0.0,
        };
        Self {
            stage_started: std::time::Instant::now(),
            speed_fps: None,
            stage: ProcessingStage::Preparing,
            frames: None,
            percent: None,
            analysis_share,
        }
    }

    pub fn stage(&self) -> ProcessingStage {
        self.stage
    }
    pub fn frames(&self) -> Option<(u64, u64)> {
        self.frames
    }
    /// Estimated percentage without rounding. A successful return confirms completion.
    pub fn percent(&self) -> Option<f64> {
        self.percent
    }

    /// Keep the last frame sample stable across UI redraws.
    pub fn speed_fps(&self) -> Option<f64> {
        self.speed_fps
    }

    pub fn stage_remaining_seconds(&self) -> Option<f64> {
        let (current, total) = self.frames?;
        Some((total - current) as f64 / self.speed_fps()?)
    }

    pub fn update_frames(&mut self, stage: ProcessingStage, current: u64, total: u64) {
        self.update_frames_with_fps(stage, current, total, None);
    }

    pub fn update_frames_with_fps(
        &mut self,
        stage: ProcessingStage,
        current: u64,
        total: u64,
        fps: Option<f64>,
    ) {
        if self.stage != stage {
            self.stage_started = std::time::Instant::now();
        }
        self.stage = stage;
        self.frames = (stage != ProcessingStage::Preparing && total > 0)
            .then_some((current, total.max(current)));
        self.speed_fps = self.frames.and_then(|(current, _)| {
            // Pipeline and rotation analysis count frames in Rust. Use the stage
            // average only for paths without FFmpeg stats, sampled at event time.
            let rate = fps.unwrap_or_else(|| {
                let elapsed = self.stage_started.elapsed().as_secs_f64();
                if elapsed < 0.5 {
                    0.0
                } else {
                    current as f64 / elapsed
                }
            });
            (rate.is_finite() && rate > 0.0).then_some(rate)
        });
        if let Some((current, total)) = self.frames {
            let ratio = current as f64 / total as f64;
            let estimated = match stage {
                ProcessingStage::Preparing => 0.0,
                ProcessingStage::Analyzing => self.analysis_share * ratio,
                ProcessingStage::Encoding => {
                    self.analysis_share + (100.0 - self.analysis_share) * ratio
                }
            };
            self.percent = Some(self.percent.unwrap_or(0.0).max(estimated.min(99.0)));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Backend, ProcessingOptions, ProcessingStage, ProgressTracker};

    #[test]
    fn ffmpeg_rate_is_immediate_and_can_change_without_a_new_frame() {
        let mut tracker = ProgressTracker::new(&Default::default());
        let stage = ProcessingStage::Encoding;
        tracker.update_frames_with_fps(stage, 207, 1007, Some(80.0));
        assert_eq!(tracker.speed_fps(), Some(80.0));
        assert_eq!(tracker.stage_remaining_seconds(), Some(10.0));
        tracker.update_frames_with_fps(stage, 207, 1007, Some(64.0));
        assert_eq!(tracker.speed_fps(), Some(64.0));
        for rate in [0., f64::NAN, f64::INFINITY] {
            tracker.update_frames_with_fps(stage, 207, 1007, Some(rate));
            assert_eq!(tracker.stage_remaining_seconds(), None);
        }
        tracker.update_frames(ProcessingStage::Analyzing, 0, 100);
        tracker.stage_started -= std::time::Duration::from_secs(1);
        tracker.update_frames(ProcessingStage::Analyzing, 40, 100);
        let sampled = tracker.speed_fps().unwrap();
        tracker.stage_started -= std::time::Duration::from_secs(1);
        assert_eq!(tracker.speed_fps(), Some(sampled));
    }

    #[test]
    fn frame_estimates_cannot_move_the_progress_bar_backward_or_complete_the_job() {
        let mut job = ProgressTracker::new(&ProcessingOptions {
            backend: Backend::Pipeline,
            ..Default::default()
        });
        job.update_frames(ProcessingStage::Preparing, 0, 0);
        assert_eq!(job.frames, None);
        assert_eq!(job.percent, None);
        job.update_frames(ProcessingStage::Encoding, 4, 480);
        assert!((job.percent().unwrap() - 100.0 / 120.0).abs() < 1e-10);
        job.update_frames(ProcessingStage::Encoding, 50, 100);
        assert_eq!(job.percent, Some(50.0));
        job.update_frames(ProcessingStage::Encoding, 60, 150);
        assert_eq!(job.percent, Some(50.0));
        job.update_frames(ProcessingStage::Encoding, 150, 150);
        assert_eq!(job.percent, Some(99.0));
    }

    #[test]
    fn legacy_analysis_progress_accounts_for_whether_encoding_is_requested() {
        let mut video = ProgressTracker::new(&ProcessingOptions {
            output: Some("video.mp4".into()),
            ..Default::default()
        });
        video.update_frames(ProcessingStage::Analyzing, 100, 100);
        video.update_frames(ProcessingStage::Encoding, 0, 120);
        assert_eq!(video.percent, Some(40.0));
        video.update_frames(ProcessingStage::Encoding, 60, 120);
        assert_eq!(video.percent, Some(70.0));

        let mut commands = ProgressTracker::new(&ProcessingOptions {
            cmd: Some("rotation.cmd".into()),
            ..Default::default()
        });
        commands.update_frames(ProcessingStage::Analyzing, 70, 100);
        assert_eq!(commands.percent, Some(70.0));
    }
}
