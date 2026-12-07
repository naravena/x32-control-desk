use eframe::egui::Color32;

thread_local! {
    static TEXT_SCALE: std::cell::Cell<f32> = const { std::cell::Cell::new(1.0) };
}

pub(super) fn text_size(size: f32) -> f32 {
    TEXT_SCALE.with(|scale| (size * scale.get()).max(12.0))
}

#[derive(Clone, Copy)]
pub(super) struct Theme {
    pub(super) accent: Color32,
    pub(super) accent_text: Color32,
    pub(super) accent_hover: Color32,
    pub(super) accent_soft: Color32,
    pub(super) canvas: Color32,
    pub(super) surface: Color32,
    pub(super) surface_alt: Color32,
    pub(super) outline: Color32,
    pub(super) outline_bright: Color32,
    pub(super) text_main: Color32,
    pub(super) text_secondary: Color32,
    pub(super) on_accent: Color32,
    pub(super) danger: Color32,
    pub(super) warning: Color32,
    pub(super) success: Color32,
    pub(super) selection: Color32,
    pub(super) neutral: Color32,
    pub(super) meter_caution: Color32,
    pub(super) meter_clip: Color32,
    pub(super) meter_track: Color32,
    pub(super) fader_panel: Color32,
    pub(super) fader_groove: Color32,
    pub(super) shadow_tint: Color32,
    pub(super) ambient_blue: Color32,
    pub(super) ambient_violet: Color32,
    pub(super) ambient_outline: Color32,
    pub(super) eq_background: Color32,
    pub(super) eq_grid: Color32,
    pub(super) eq_axis: Color32,
    pub(super) eq_curve: Color32,
    pub(super) eq_bands: [Color32; 6],
    pub(super) eq_node: Color32,
    pub(super) eq_node_text: Color32,
    pub(super) channel_palette: [Color32; 8],
}

impl Theme {
    fn new(dark: bool) -> Self {
        let channel_palette = [
            Color32::from_rgb(115, 126, 137), Color32::from_rgb(210, 54, 54),
            Color32::from_rgb(37, 143, 82), Color32::from_rgb(190, 143, 0),
            Color32::from_rgb(27, 105, 190), Color32::from_rgb(172, 49, 142),
            Color32::from_rgb(0, 139, 154), Color32::from_rgb(132, 143, 153),
        ];
        if dark {
            Self {
                accent: Color32::from_rgb(0, 105, 177), accent_text: Color32::from_rgb(111, 191, 255),
                accent_hover: Color32::from_rgb(87, 181, 244), accent_soft: Color32::from_rgb(35, 54, 72),
                canvas: Color32::from_rgb(17, 24, 33), surface: Color32::from_rgb(29, 39, 51),
                surface_alt: Color32::from_rgb(36, 48, 62), outline: Color32::from_rgb(103, 120, 139),
                outline_bright: Color32::from_rgb(179, 196, 212), text_main: Color32::from_rgb(240, 244, 249),
                text_secondary: Color32::from_rgb(210, 220, 230), on_accent: Color32::WHITE,
                danger: Color32::from_rgb(180, 34, 28),
                warning: Color32::from_rgb(255, 204, 115), success: Color32::from_rgb(74, 222, 128),
                selection: Color32::from_rgb(87, 181, 244), neutral: Color32::from_rgb(132, 143, 153),
                meter_clip: Color32::from_rgb(180, 34, 28), meter_caution: Color32::from_rgb(202, 115, 0), meter_track: Color32::from_rgb(50, 62, 75),
                fader_panel: Color32::from_rgb(40, 54, 69), fader_groove: Color32::from_rgb(103, 120, 139),
                shadow_tint: Color32::from_rgba_unmultiplied(28, 54, 80, 28),
                ambient_blue: Color32::from_rgba_unmultiplied(100, 177, 229, 24),
                ambient_violet: Color32::from_rgba_unmultiplied(115, 151, 221, 18),
                ambient_outline: Color32::from_rgba_unmultiplied(255, 255, 255, 85),
                eq_background: Color32::from_rgb(32, 31, 30), eq_grid: Color32::from_rgb(188, 203, 208),
                eq_axis: Color32::from_rgb(129, 158, 165), eq_curve: Color32::from_rgb(71, 220, 187),
                eq_bands: [Color32::from_rgb(255, 195, 74), Color32::from_rgb(92, 176, 255),
                    Color32::from_rgb(244, 115, 177), Color32::from_rgb(183, 142, 255),
                    Color32::from_rgb(255, 133, 87), Color32::from_rgb(117, 218, 112)],
                eq_node: Color32::from_rgb(235, 239, 242), eq_node_text: Color32::from_rgb(32, 31, 30),
                channel_palette,
            }
        } else {
            Self {
                accent: Color32::from_rgb(0, 90, 158), accent_text: Color32::from_rgb(0, 90, 158),
                accent_hover: Color32::from_rgb(0, 78, 138), accent_soft: Color32::from_rgb(224, 240, 252),
                canvas: Color32::from_rgb(229, 239, 249), surface: Color32::WHITE,
                surface_alt: Color32::from_rgb(248, 250, 252), outline: Color32::from_rgb(130, 145, 160),
                outline_bright: Color32::from_rgb(86, 101, 116), text_main: Color32::from_rgb(32, 31, 30),
                text_secondary: Color32::from_rgb(80, 80, 80), on_accent: Color32::WHITE,
                danger: Color32::from_rgb(180, 34, 28),
                warning: Color32::from_rgb(145, 70, 0), success: Color32::from_rgb(16, 124, 16),
                selection: Color32::from_rgb(0, 90, 158), neutral: Color32::from_rgb(82, 95, 108),
                meter_clip: Color32::from_rgb(180, 34, 28), meter_caution: Color32::from_rgb(202, 115, 0), meter_track: Color32::from_rgb(226, 231, 235),
                fader_panel: Color32::from_rgb(235, 240, 245), fader_groove: Color32::from_rgb(193, 204, 215),
                shadow_tint: Color32::from_rgba_unmultiplied(28, 54, 80, 18),
                ambient_blue: Color32::from_rgba_unmultiplied(100, 177, 229, 18),
                ambient_violet: Color32::from_rgba_unmultiplied(115, 151, 221, 14),
                ambient_outline: Color32::from_rgba_unmultiplied(255, 255, 255, 130),
                eq_background: Color32::from_rgb(246, 248, 250), eq_grid: Color32::from_rgb(105, 118, 130),
                eq_axis: Color32::from_rgb(55, 75, 92), eq_curve: Color32::from_rgb(0, 105, 91),
                eq_bands: [Color32::from_rgb(156, 99, 0), Color32::from_rgb(0, 90, 158),
                    Color32::from_rgb(168, 45, 99), Color32::from_rgb(103, 68, 160),
                    Color32::from_rgb(169, 65, 20), Color32::from_rgb(26, 112, 44)],
                eq_node: Color32::WHITE, eq_node_text: Color32::from_rgb(32, 31, 30),
                channel_palette,
            }
        }
    }
}

thread_local! {
    static ACTIVE_THEME: std::cell::Cell<Theme> = std::cell::Cell::new(Theme::new(true));
}

pub(super) fn theme() -> Theme { ACTIVE_THEME.with(std::cell::Cell::get) }
pub(super) fn set_theme(dark: bool) { ACTIVE_THEME.with(|current| current.set(Theme::new(dark))); }
pub(super) fn set_text_scale(scale: f32) { TEXT_SCALE.with(|current| current.set(scale)); }

pub(super) fn x32_color_name(color: i32) -> &'static str {
    match color.rem_euclid(16) % 8 {
        0 => "Sin color", 1 => "Rojo", 2 => "Verde", 3 => "Amarillo",
        4 => "Azul", 5 => "Magenta", 6 => "Cian", _ => "Blanco",
    }
}

pub(super) fn x32_color_rgb(color: i32) -> Color32 { theme().channel_palette[color.rem_euclid(8) as usize] }

pub(super) fn x32_color_tint(color: i32) -> Color32 {
    if color.rem_euclid(16) % 8 == 0 { return theme().surface; }
    let foreground = x32_color_rgb(color);
    let background = theme().surface;
    let blend = |component: u8, base: u8| ((component as u16 * 12 + base as u16 * 88) / 100) as u8;
    Color32::from_rgb(blend(foreground.r(), background.r()), blend(foreground.g(), background.g()), blend(foreground.b(), background.b()))
}



