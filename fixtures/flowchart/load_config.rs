// Fixture for V3 (function flowchart): early `?` exits, an `if` early return and a loop.
use std::{fs, path::Path};

pub fn load_config(path: &Path) -> Result<Config, Error> {
    let text = fs::read_to_string(path)?;
    let cfg: Config = toml::from_str(&text)?;
    if cfg.workers == 0 {
        return Err(Error::InvalidWorkers);
    }
    for plugin in &cfg.plugins {
        plugin.validate()?;
    }
    Ok(cfg)
}
