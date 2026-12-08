//! Lossless legacy import and non-destructive versioned storage with injected paths.
use crate::state::{Error, Setting};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, path::Path};
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PresetFile {
    pub version: u16,
    pub presets: BTreeMap<String, BTreeMap<String, Setting>>,
    pub legacy_rows: Vec<Vec<String>>,
}
impl Default for PresetFile {
    fn default() -> Self {
        Self {
            version: 1,
            presets: BTreeMap::new(),
            legacy_rows: Vec::new(),
        }
    }
}
pub fn load(path: &Path) -> Result<PresetFile, Error> {
    let file: PresetFile = serde_json::from_slice(&std::fs::read(path)?)?;
    if file.version != 1 {
        return Err(Error::Version);
    }
    Ok(file)
}
pub fn save(path: &Path, file: &PresetFile) -> Result<(), Error> {
    if file.version != 1 {
        return Err(Error::Version);
    }
    if file
        .presets
        .values()
        .flat_map(|p| p.values())
        .any(|v| matches!(v,Setting::Number(n) if !n.is_finite()))
    {
        return Err(Error::Range);
    }
    let parent = path.parent().ok_or(Error::Range)?;
    std::fs::create_dir_all(parent)?;
    let temp = path.with_extension("json.tmp");
    let mut options = std::fs::OpenOptions::new();
    let mut output = options.write(true).create_new(true).open(&temp)?;
    use std::io::Write;
    output.write_all(&serde_json::to_vec_pretty(file)?)?;
    output.sync_all()?;
    drop(output);
    // Refuse to overwrite: caller selects a fresh destination or explicitly backs up.
    if path.exists() {
        std::fs::remove_file(&temp)?;
        return Err(Error::Permission);
    }
    std::fs::rename(temp, path)?;
    Ok(())
}
pub fn import_tsv(source: &Path, destination: &Path) -> Result<PresetFile, Error> {
    let text = std::fs::read_to_string(source)?;
    let file = PresetFile {
        legacy_rows: text
            .lines()
            .map(|line| line.split('\t').map(str::to_owned).collect())
            .collect(),
        ..PresetFile::default()
    };
    save(destination, &file)?;
    Ok(file)
}
