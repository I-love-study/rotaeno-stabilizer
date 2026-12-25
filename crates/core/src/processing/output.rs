use super::ProcessingOptions;
use std::path::Path;
/// Encode beside each destination and publish only after the backend succeeds.
/// TempPath closes the file handle before FFmpeg opens it on Windows.
pub(super) fn write_outputs(
    opts: &ProcessingOptions,
    run: impl FnOnce(&ProcessingOptions) -> anyhow::Result<()>,
) -> anyhow::Result<()> {
    use anyhow::Context;
    let mut staged = opts.clone();
    let mut outputs = Vec::new();
    for path in [&mut staged.output, &mut staged.mask, &mut staged.cmd] {
        let Some(destination) = path.as_ref() else {
            continue;
        };
        let parent = destination
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or(Path::new("."));
        // Preserve the extension so FFmpeg can choose the output container.
        let mut suffix = std::ffi::OsString::new();
        if let Some(extension) = destination.extension() {
            suffix.push(".");
            suffix.push(extension);
        }
        let temp = tempfile::Builder::new()
            .prefix(".rotaeno-")
            .suffix(&suffix)
            .tempfile_in(parent)
            .with_context(|| format!("Cannot stage output: {}", destination.display()))?
            .into_temp_path();
        outputs.push((temp, destination.clone()));
        *path = Some(outputs.last().unwrap().0.to_path_buf());
    }
    // The staged files already exist and belong exclusively to this job.
    staged.force = true;
    run(&staged)?;
    if outputs.len() == 1 && opts.force {
        let (temp, path) = outputs.pop().unwrap();
        temp.persist(&path)
            .map_err(|e| e.error)
            .with_context(|| format!("Cannot publish output: {}", path.display()))?;
        return Ok(());
    }
    let mut published = Vec::new();
    for (temp, destination) in outputs {
        let result = (|| -> anyhow::Result<()> {
            let identity = same_file::Handle::from_path(&temp)?;
            let backup = if opts.force && destination.try_exists()? {
                anyhow::ensure!(
                    destination.symlink_metadata()?.is_file(),
                    "Cannot replace a directory or symbolic link"
                );
                let dir = tempfile::Builder::new()
                    .prefix(".rotaeno-backup-")
                    .tempdir_in(temp.parent().unwrap())?;
                std::fs::rename(&destination, dir.path().join("original"))?;
                Some(dir)
            } else {
                None
            };
            published.push((destination.clone(), backup, None));
            // Even with force, preserve files created after the backup step.
            temp.persist_noclobber(&destination).map_err(|e| e.error)?;
            published.last_mut().unwrap().2 = Some(identity);
            Ok(())
        })();
        if let Err(error) = result {
            let mut failures = Vec::new();
            for (path, backup, committed) in published.into_iter().rev() {
                if let Some(identity) = committed
                    && same_file::Handle::from_path(&path).is_ok_and(|current| current == identity)
                    && let Err(e) = std::fs::remove_file(&path)
                    && e.kind() != std::io::ErrorKind::NotFound
                {
                    failures.push(format!("Cannot remove {}: {e}", path.display()));
                }
                if let Some(dir) = backup {
                    let original = dir.path().join("original");
                    // Keep the backup if another writer has claimed the destination.
                    let restore = path.symlink_metadata();
                    if !matches!(restore,Err(ref e) if e.kind()==std::io::ErrorKind::NotFound)
                        || std::fs::rename(&original, &path).is_err()
                    {
                        let _ = dir.keep();
                        failures.push(format!(
                            "Recover {} from {}",
                            path.display(),
                            original.display()
                        ));
                    }
                }
            }
            let details = if failures.is_empty() {
                String::new()
            } else {
                format!("; {}", failures.join("; "))
            };
            return Err(error.context(format!(
                "Cannot publish output: {}{details}",
                destination.display()
            )));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn late_failure_restores_overwrites_and_removes_new_files() {
        for force in [false, true] {
            let dir = tempfile::tempdir().unwrap();
            let video = dir.path().join("video.mp4");
            let mask = dir.path().join("mask.mp4");
            let commands = dir.path().join("rotation.cmd");
            let opts = ProcessingOptions {
                output: Some(video.clone()),
                mask: Some(mask.clone()),
                cmd: Some(commands.clone()),
                force,
                ..Default::default()
            };
            if force {
                std::fs::write(&video, b"old").unwrap();
            }
            let result = write_outputs(&opts, |staged| {
                std::fs::write(staged.output.as_ref().unwrap(), b"new")?;
                std::fs::create_dir(&commands)?;
                Ok(())
            });
            assert!(result.is_err());
            assert!(!mask.exists());
            assert!(commands.is_dir());
            if force {
                assert_eq!(std::fs::read(&video).unwrap(), b"old");
            } else {
                assert!(!video.exists());
            }
            assert_eq!(
                dir.path().read_dir().unwrap().count(),
                1 + usize::from(force)
            );
        }
    }
}
