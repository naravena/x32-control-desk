use eframe::egui::Color32;

thread_local! {
    static TEXT_SCALE: std::cell::Cell<f32> = const { std::cell::Cell::new(1.0) };
}

pub(super) fn text_size(size: f32) -> f32 {
    TEXT_SCALE.with(|scale| (size * scale.get()).max(12.0))
}

#[derive(Clone, Copy)]
pub(super) struct Theme {
    pub(super) accent: Color32, pub(super) accent_text: Color32, pub(super) accent_hover: Color32, pub(super) accent_soft: Color32,
    pub(super) canvas: Color32, pub(super) surface: Color32, pub(super) surface_alt: Color32, pub(super) outline: Color32,
    pub(super) text_main: Color32, pub(super) text_secondary: Color32, pub(super) warning: Color32,
    pub(super) meter_good: Color32, pub(super) meter_caution: Color32, pub(super) meter_clip: Color32,
    pub(super) meter_track: Color32, pub(super) fader_panel: Color32, pub(super) fader_groove: Color32,
}

impl Theme {
    fn new(dark: bool) -> Self {
        if dark {
            Self {
                accent: Color32::from_rgb(0, 105, 177), accent_text: Color32::from_rgb(111, 191, 255), accent_hover: Color32::from_rgb(87, 181, 244),
                accent_soft: Color32::from_rgb(35, 54, 72), canvas: Color32::from_rgb(17, 24, 33),
                surface: Color32::from_rgb(29, 39, 51), surface_alt: Color32::from_rgb(36, 48, 62),
                outline: Color32::from_rgb(103, 120, 139), text_main: Color32::from_rgb(240, 244, 249),
                text_secondary: Color32::from_rgb(210, 220, 230), warning: Color32::from_rgb(255, 190, 105),
                meter_good: Color32::from_rgb(16, 124, 16), meter_caution: Color32::from_rgb(202, 115, 0),
                meter_clip: Color32::from_rgb(180, 34, 28), meter_track: Color32::from_rgb(50, 62, 75),
                fader_panel: Color32::from_rgb(40, 54, 69), fader_groove: Color32::from_rgb(103, 120, 139),
            }
        } else {
            Self {
                accent: Color32::from_rgb(0, 90, 158), accent_text: Color32::from_rgb(0, 90, 158), accent_hover: Color32::from_rgb(0, 78, 138),
                accent_soft: Color32::from_rgb(224, 240, 252), canvas: Color32::from_rgb(229, 239, 249),
                surface: Color32::WHITE, surface_alt: Color32::from_rgb(248, 250, 252),
                outline: Color32::from_rgb(203, 216, 229), text_main: Color32::from_rgb(32, 31, 30),
                text_secondary: Color32::from_rgb(80, 80, 80), warning: Color32::from_rgb(166, 60, 0),
                meter_good: Color32::from_rgb(16, 124, 16), meter_caution: Color32::from_rgb(202, 115, 0),
                meter_clip: Color32::from_rgb(180, 34, 28), meter_track: Color32::from_rgb(226, 231, 235),
                fader_panel: Color32::from_rgb(235, 240, 245), fader_groove: Color32::from_rgb(193, 204, 215),
            }
        }
    }
}

thread_local! {
    static ACTIVE_THEME: std::cell::Cell<Theme> = std::cell::Cell::new(Theme::new(true));
}

pub(super) fn theme() -> Theme { ACTIVE_THEME.with(std::cell::Cell::get) }


pub(super) fn set_theme(dark: bool) {
    ACTIVE_THEME.with(|current| current.set(Theme::new(dark)));
}

pub(super) fn set_text_scale(scale: f32) {
    TEXT_SCALE.with(|current| current.set(scale));
}

pub(super) fn x32_color_name(color: i32) -> &'static str {
    match color.rem_euclid(16) % 8 {
        0 => "Sin color", 1 => "Rojo", 2 => "Verde", 3 => "Amarillo",
        4 => "Azul", 5 => "Magenta", 6 => "Cian", _ => "Blanco",
    }
}

pub(super) fn x32_color_rgb(color: i32) -> Color32 {
    match color.rem_euclid(16) % 8 {
        0 => Color32::from_rgb(115, 126, 137), 1 => Color32::from_rgb(210, 54, 54),
        2 => Color32::from_rgb(37, 143, 82), 3 => Color32::from_rgb(190, 143, 0),
        4 => Color32::from_rgb(27, 105, 190), 5 => Color32::from_rgb(172, 49, 142),
        6 => Color32::from_rgb(0, 139, 154), _ => Color32::from_rgb(132, 143, 153),
    }
}

pub(super) fn x32_color_tint(color: i32) -> Color32 {
    if color.rem_euclid(16) % 8 == 0 { return theme().surface; }
    let foreground = x32_color_rgb(color);
    let background = theme().surface;
    let blend = |component: u8, base: u8| ((component as u16 * 12 + base as u16 * 88) / 100) as u8;
    Color32::from_rgb(blend(foreground.r(), background.r()), blend(foreground.g(), background.g()), blend(foreground.b(), background.b()))
}

