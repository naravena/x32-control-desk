pub(super) const DEFAULT_HOST: &str = "192.168.1.113";
pub(super) const DEFAULT_PORT: u16 = 10023;

use std::path::PathBuf;

#[derive(Clone, Copy)]
pub(super) struct UiSettings {
    pub(super) ui_scale: f32,
    pub(super) text_scale: f32,
    pub(super) dark_theme: bool,
    pub(super) reduce_animations: bool,
    pub(super) channel_width: f32,
    pub(super) fader_width: f32,
    pub(super) fader_knob_diameter: f32,
    pub(super) fader_height: f32,
    pub(super) button_height: f32,
}

impl Default for UiSettings {
    fn default() -> Self {
        Self {
            ui_scale: 1.0,
            text_scale: 1.0,
            dark_theme: true,
            reduce_animations: false,
            channel_width: 120.0,
            fader_width: 44.0,
            fader_knob_diameter: 48.0,
            fader_height: 220.0,
            button_height: 44.0,
        }
    }
}


pub(super) fn settings_path() -> Option<PathBuf> {
    std::env::var_os("APPDATA")
        .or_else(|| std::env::var_os("LOCALAPPDATA"))
        .map(PathBuf::from)
        .map(|path| path.join("X32 Control Desk").join("settings.ini"))
}

pub(super) fn load_ui_settings() -> UiSettings {
    let mut settings = UiSettings::default();
    let Some(path) = settings_path() else {
        return settings;
    };
    let Ok(contents) = std::fs::read_to_string(path) else {
        return settings;
    };
    for line in contents.lines() {
        let Some((key, raw_value)) = line.split_once('=') else {
            continue;
        };
        let Ok(value) = raw_value.trim().parse::<f32>() else {
            continue;
        };
        match key.trim() {
            "ui_scale" => settings.ui_scale = value.clamp(0.8, 1.5),
            "text_scale" => settings.text_scale = value.clamp(0.85, 1.5),
            "dark_theme" => settings.dark_theme = value != 0.0,
            "reduce_animations" => settings.reduce_animations = value != 0.0,
            "channel_width" => settings.channel_width = value.clamp(60.0, 120.0),
            "fader_width" => settings.fader_width = value.clamp(16.0, 48.0),
            "fader_knob_diameter" => settings.fader_knob_diameter = value.clamp(20.0, 64.0),
            "fader_height" => settings.fader_height = value.clamp(150.0, 360.0),
            "button_height" => settings.button_height = value.clamp(40.0, 72.0),
            _ => {}
        }
    }
    settings
}

pub(super) fn save_ui_settings(settings: UiSettings) {
    let Some(path) = settings_path() else { return };
    let Some(parent) = path.parent() else { return };
    if std::fs::create_dir_all(parent).is_err() {
        return;
    }
    let contents = format!(
        "ui_scale={:.2}\ntext_scale={:.2}\ndark_theme={}\nchannel_width={:.0}\nfader_width={:.0}\nfader_knob_diameter={:.0}\nfader_height={:.0}\nbutton_height={:.0}\nreduce_animations={}\n",
        settings.ui_scale, settings.text_scale, u8::from(settings.dark_theme), settings.channel_width, settings.fader_width, settings.fader_knob_diameter, settings.fader_height, settings.button_height, u8::from(settings.reduce_animations),
    );
    let last_host = std::fs::read_to_string(&path).ok().and_then(|saved| saved.lines().find(|line| line.starts_with("last_host=")).map(str::to_owned));
    let contents = if let Some(host) = last_host { format!("{contents}{host}\n") } else { contents };
    let _ = std::fs::write(path, contents);
}




pub(super) fn load_last_host() -> Option<String> {
    let contents = std::fs::read_to_string(settings_path()?).ok()?;
    contents.lines().find_map(|line| line.strip_prefix("last_host=").map(str::trim).filter(|host| !host.is_empty()).map(str::to_owned))
}

pub(super) fn save_last_host(host: &str) {
    let Some(path) = settings_path() else { return };
    let Some(parent) = path.parent() else { return };
    if std::fs::create_dir_all(parent).is_err() { return; }
    let old = std::fs::read_to_string(&path).unwrap_or_default();
    let mut lines: Vec<String> = old.lines().filter(|line| !line.starts_with("last_host=")).map(str::to_owned).collect();
    lines.push(format!("last_host={host}"));
    let _ = std::fs::write(path, lines.join("\n") + "\n");
}

