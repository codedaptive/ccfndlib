use crate::{findings_config, Error};
use ccutillib::config_file::Error as ConfigError;
use serde::Deserialize;
use std::path::Path;

#[derive(Deserialize)]
struct Settings {
    human_review_severities: Option<Vec<u8>>,
}

pub fn review_guidance(directory: &Path, severity: u8) -> Result<Option<bool>, Error> {
    if directory.as_os_str().is_empty() || !(1..=3).contains(&severity) {
        return Err(Error::Invalid);
    }
    let settings = findings_config(directory)
        .and_then(|config| config.read::<Settings>())
        .map_err(|error| match error {
            ConfigError::Decode(_) | ConfigError::InvalidStem => Error::Invalid,
            _ => Error::Storage,
        })?;
    let Some(levels) = settings.and_then(|s| s.human_review_severities) else {
        return Ok(None);
    };
    if levels.iter().any(|level| !(1..=3).contains(level)) {
        return Err(Error::Invalid);
    }
    Ok(Some(levels.contains(&severity)))
}
