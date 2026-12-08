//! Lossless legacy import and non-destructive versioned storage with injected paths.
use crate::state::{Error, Setting};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, path::Path};
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ApplyPreset {
    pub session_id: String,
    pub target: crate::state::Target,
    pub confirmed: bool,
    pub values: BTreeMap<String, Setting>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ApplyResult {
    pub total: usize,
    pub sent: usize,
    pub outcome: crate::safety::ApplyOutcome,
    pub message: String,
}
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
    let mut file = PresetFile {
        legacy_rows: text
            .lines()
            .map(|line| line.split('\t').map(str::to_owned).collect())
            .collect(),
        ..PresetFile::default()
    };
    convert_rows(&mut file)?;
    save(destination, &file)?;
    Ok(file)
}

/// Convert supported legacy formats while retaining every original row, including invalid ones.
pub fn from_tsv(text: &str) -> Result<PresetFile, Error> {
    if text.len() > 1024 * 1024 {
        return Err(Error::Range);
    }
    let mut file = PresetFile {
        legacy_rows: text
            .lines()
            .map(|line| line.split('\t').map(str::to_owned).collect())
            .collect(),
        ..PresetFile::default()
    };
    convert_rows(&mut file)?;
    Ok(file)
}
fn convert_rows(file: &mut PresetFile) -> Result<(), Error> {
    for row in &file.legacy_rows {
        if !matches!(row.len(), 24 | 49 | 51) || row[0].trim().is_empty() {
            continue;
        }
        let mut fields = Vec::<(String, usize, bool, f32)>::new();
        fields.extend([
            ("eq.on".into(), 1, true, 1.0),
            ("preamp.hpon".into(), 2, true, 1.0),
            ("preamp.hpf".into(), 3, false, 1.0),
        ]);
        for band in 1..=4 {
            for (offset, suffix, max) in [
                (0, "on", 1.0),
                (1, "type", 5.0),
                (2, "f", 1.0),
                (3, "g", 1.0),
                (4, "q", 1.0),
            ] {
                fields.push((
                    format!("eq.{band}.{suffix}"),
                    4 + (band - 1) * 5 + offset,
                    offset == 0,
                    max,
                ));
            }
        }
        if row.len() >= 49 {
            for (index, key, boolean, max) in [
                (24, "preamp.trim", false, 1.0),
                (25, "preamp.invert", true, 1.0),
                (26, "mix.pan", false, 1.0),
                (27, "grp.dca", false, 255.0),
                (28, "grp.mute", false, 63.0),
                (29, "gate.on", true, 1.0),
                (30, "gate.mode", false, 4.0),
                (31, "gate.thr", false, 1.0),
                (32, "gate.range", false, 1.0),
                (33, "gate.attack", false, 1.0),
                (34, "gate.hold", false, 1.0),
                (35, "gate.release", false, 1.0),
                (36, "dyn.on", true, 1.0),
                (37, "dyn.mode", false, 1.0),
                (38, "dyn.det", false, 1.0),
                (39, "dyn.env", false, 1.0),
                (40, "dyn.thr", false, 1.0),
                (41, "dyn.ratio", false, 11.0),
                (42, "dyn.knee", false, 1.0),
                (43, "dyn.mgain", false, 1.0),
                (44, "dyn.attack", false, 1.0),
                (45, "dyn.hold", false, 1.0),
                (46, "dyn.release", false, 1.0),
                (47, "dyn.mix", false, 1.0),
                (48, "dyn.auto", true, 1.0),
            ] {
                fields.push((key.into(), index, boolean, max));
            }
        }
        let mut preset = BTreeMap::new();
        let mut valid = true;
        for (key, index, boolean, max) in fields {
            let Ok(value) = row[index].parse::<f32>() else {
                valid = false;
                break;
            };
            if !value.is_finite()
                || !(0.0..=max).contains(&value)
                || (boolean && value != 0.0 && value != 1.0)
                || (max > 1.0 && value.fract() != 0.0)
            {
                valid = false;
                break;
            }
            preset.insert(
                key,
                if boolean {
                    Setting::Bool(value == 1.0)
                } else {
                    Setting::Number(value)
                },
            );
        }
        if !valid {
            continue;
        }
        if row.len() == 51 {
            preset.insert("config.name".into(), Setting::Text(row[49].clone()));
            if let Ok(color) = row[50].parse::<u8>()
                && color <= 15
            {
                preset.insert("config.color".into(), Setting::Number(color as f32));
            }
        }
        let mut name = row[0].clone();
        let mut suffix = 2u32;
        while file.presets.contains_key(&name) {
            name = format!("{} ({suffix})", row[0]);
            suffix = suffix.checked_add(1).ok_or(Error::Range)?;
        }
        file.presets.insert(name, preset);
    }
    Ok(())
}
/// Append-only generations: no existing JSON or original TSV is overwritten.
pub fn save_generation(directory: &Path, file: &PresetFile) -> Result<std::path::PathBuf, Error> {
    std::fs::create_dir_all(directory)?;
    let lock = directory.join("presets.lock");
    let handle = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&lock)?;
    let result = (|| {
        let next = latest_generation(directory)?
            .map(|(index, _)| index.checked_add(1).ok_or(Error::Range))
            .transpose()?
            .unwrap_or(1);
        let path = directory.join(format!("presets-{next:020}.json"));
        save(&path, file)?;
        Ok(path)
    })();
    drop(handle);
    let cleanup = std::fs::remove_file(lock);
    match (result, cleanup) {
        (Ok(path), Ok(())) => Ok(path),
        (Err(error), _) => Err(error),
        (_, Err(error)) => Err(error.into()),
    }
}
fn latest_generation(directory: &Path) -> Result<Option<(u64, std::path::PathBuf)>, Error> {
    if !directory.exists() {
        return Ok(None);
    }
    let mut latest = None;
    for entry in std::fs::read_dir(directory)? {
        let entry = entry?;
        let name = entry.file_name();
        let Some(name) = name.to_str() else { continue };
        let Some(index) = name
            .strip_prefix("presets-")
            .and_then(|v| v.strip_suffix(".json"))
            .and_then(|v| v.parse::<u64>().ok())
        else {
            continue;
        };
        if latest.as_ref().is_none_or(|(current, _)| index > *current) {
            latest = Some((index, entry.path()));
        }
    }
    Ok(latest)
}
pub fn load_latest(directory: &Path) -> Result<PresetFile, Error> {
    if let Some((_, path)) = latest_generation(directory)? {
        load(&path)
    } else {
        let original = directory.join("presets-v1.json");
        if original.exists() {
            load(&original)
        } else {
            Ok(PresetFile::default())
        }
    }
}
