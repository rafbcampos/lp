use std::fs;
use std::path::{Path, PathBuf};

use lp_engine::Limits;
use lp_engine::log::{CommandLog, Rendered};

use crate::{Error, wav};

pub const LOG_EXTENSION: &str = "lplog";

pub fn render(log_path: &Path) -> Result<Rendered, Error> {
    let log = CommandLog::decode(&fs::read(log_path)?)
        .map_err(|error| format!("{}: {error}", log_path.display()))?;
    Ok(log.replay(&Limits::FULL))
}

pub fn logs(dir: &Path) -> Result<Vec<PathBuf>, Error> {
    let mut logs = Vec::new();
    for entry in fs::read_dir(dir)? {
        let path = entry?.path();
        if path.extension().is_some_and(|extension| extension == LOG_EXTENSION) {
            logs.push(path);
        }
    }
    logs.sort();
    Ok(logs)
}

pub fn bless(log_path: &Path) -> Result<(), Error> {
    let rendered = render(log_path)?;
    wav::write(&log_path.with_extension("wav"), &rendered)?;
    fs::write(log_path.with_extension("replies"), &rendered.replies)?;
    Ok(())
}

pub fn check(log_path: &Path) -> Result<(), Error> {
    let rendered = render(log_path)?;
    let (left, right) = wav::read(&log_path.with_extension("wav"))?;
    let replies = fs::read(log_path.with_extension("replies"))?;
    let name = log_path.display();

    if rendered.left.len() != left.len() {
        return Err(format!(
            "{name}: rendered {} frames, the reference has {}",
            rendered.left.len(),
            left.len()
        )
        .into());
    }
    for (channel, rendered, reference) in
        [("left", &rendered.left, &left), ("right", &rendered.right, &right)]
    {
        let difference = rendered
            .iter()
            .zip(reference)
            .position(|(rendered, reference)| rendered.to_bits() != reference.to_bits());
        if let Some(frame) = difference {
            return Err(format!(
                "{name}: {channel} channel differs from the reference at frame {frame}"
            )
            .into());
        }
    }
    if rendered.replies != replies {
        let byte = rendered
            .replies
            .iter()
            .zip(&replies)
            .position(|(rendered, reference)| rendered != reference)
            .unwrap_or_else(|| rendered.replies.len().min(replies.len()));
        return Err(format!("{name}: replies differ from the reference at byte {byte}").into());
    }
    Ok(())
}
