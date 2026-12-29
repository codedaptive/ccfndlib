use std::path::Path;

use ccutillib::config_file::{ConfigFile, Error};

pub fn findings_config(dir: &Path) -> Result<ConfigFile, Error> {
    ConfigFile::new(dir, "findings")
}
