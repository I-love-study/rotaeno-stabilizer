use anyhow::{Context, Result};
use ffmpeg_sidecar::{child::FfmpegChild, command::FfmpegCommand};
use std::{
    process::{ExitStatus, Output, Stdio},
    sync::{
        Arc, Mutex, Weak,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};

type Child = Mutex<FfmpegChild>;

/// One token per job. Killing the children wakes blocked pipe readers and writers.
#[derive(Default, Clone)]
pub struct CancellationToken(Arc<CancellationState>);

#[derive(Default)]
struct CancellationState {
    cancelled: AtomicBool,
    children: Mutex<Vec<Weak<Child>>>,
}

#[derive(Debug)]
pub struct Cancelled;
impl std::fmt::Display for Cancelled {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Cancelled")
    }
}
impl std::error::Error for Cancelled {}

impl CancellationToken {
    pub fn cancel(&self) {
        self.0.cancelled.store(true, Ordering::Release);
        for child in self
            .0
            .children
            .lock()
            .unwrap()
            .iter()
            .filter_map(Weak::upgrade)
        {
            let _ = child.lock().unwrap().kill();
        }
    }
    pub fn is_cancelled(&self) -> bool {
        self.0.cancelled.load(Ordering::Acquire)
    }
    pub(crate) fn check(&self) -> Result<()> {
        anyhow::ensure!(!self.is_cancelled(), Cancelled);
        Ok(())
    }
}

pub(crate) struct FfmpegChildGuard(Arc<Child>);

pub(crate) fn spawn(
    cmd: &mut FfmpegCommand,
    token: &CancellationToken,
) -> Result<FfmpegChildGuard> {
    token.check()?;
    let child = FfmpegChildGuard(Arc::new(Mutex::new(
        cmd.spawn().context("Failed to start FFmpeg")?,
    )));
    let mut children = token.0.children.lock().unwrap();
    token.check()?;
    children.retain(|c| c.strong_count() != 0);
    children.push(Arc::downgrade(&child.0));
    Ok(child)
}

impl FfmpegChildGuard {
    pub(crate) fn child(&self) -> std::sync::MutexGuard<'_, FfmpegChild> {
        self.0.lock().unwrap()
    }
    pub(crate) fn wait(&self) -> std::io::Result<ExitStatus> {
        // Never hold the lock across a blocking wait. Cancel must still be able to kill.
        loop {
            if let Some(status) = self.child().as_inner_mut().try_wait()? {
                return Ok(status);
            }
            std::thread::sleep(Duration::from_millis(10));
        }
    }
}
impl Drop for FfmpegChildGuard {
    fn drop(&mut self) {
        let mut child = self.child();
        let _ = child.kill();
        let _ = child.wait();
    }
}

/// Sidecar has no capture API. The caller needs raw stdout and the exit status.
pub(crate) fn capture(cmd: &mut FfmpegCommand) -> std::io::Result<Output> {
    cmd.as_inner_mut().stdin(Stdio::null()).output()
}

/// Sidecar spawn requires three pipes. For a status-only probe discard both
/// streams to avoid filling either pipe while polling the deadline.
pub(super) fn run_ok(
    cmd: &mut FfmpegCommand,
    timeout: Duration,
    cancel: &CancellationToken,
) -> bool {
    if cancel.is_cancelled() {
        return false;
    }
    let Ok(mut child) = cmd
        .as_inner_mut()
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
    else {
        return false;
    };
    let deadline = Instant::now() + timeout;
    while !cancel.is_cancelled() && Instant::now() <= deadline {
        match child.try_wait() {
            Ok(Some(status)) => return status.success(),
            Ok(None) => {}
            Err(_) => break,
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    let _ = child.kill();
    let _ = child.wait();
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn already_cancelled_job_skips_probing_and_publication() {
        let cancel = CancellationToken::default();
        cancel.cancel();
        let result = crate::process_cancellable(&Default::default(), &cancel, |_| {
            panic!("progress after cancellation")
        });
        assert!(result.unwrap_err().is::<Cancelled>());
    }

    #[test]
    #[ignore = "requires ffmpeg with lavfi"]
    fn cancellation_interrupts_active_child() -> Result<()> {
        let cancel = CancellationToken::default();
        let child = spawn(
            crate::ffmpeg::command().args([
                "-v",
                "error",
                "-re",
                "-f",
                "lavfi",
                "-i",
                "color=s=64x64:d=15",
                "-f",
                "null",
                "-",
            ]),
            &cancel,
        )?;
        std::thread::sleep(Duration::from_millis(300));
        assert!(child.child().as_inner_mut().try_wait()?.is_none());
        let start = Instant::now();
        cancel.clone().cancel();
        assert!(!child.wait()?.success());
        assert!(start.elapsed() < Duration::from_secs(2));
        Ok(())
    }
}
