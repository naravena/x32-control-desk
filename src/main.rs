use eframe::egui::{self, Align, Align2, Color32, CornerRadius, Frame, Layout, RichText, Stroke, Vec2};
use std::io::ErrorKind;
use std::net::{SocketAddr, ToSocketAddrs, UdpSocket};
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::thread;
use std::time::{Duration, Instant};

thread_local! {
    static TEXT_SCALE: std::cell::Cell<f32> = const { std::cell::Cell::new(1.0) };
}

fn text_size(size: f32) -> f32 {
    TEXT_SCALE.with(|scale| (size * scale.get()).max(12.0))
}

const CHANNELS: usize = 32;
const AUX_INPUTS: usize = 8;
const FX_RETURNS: usize = 8;
const FX_ENGINES: usize = 4;
const BUSES: usize = 16;
const DCAS: usize = 8;
const MATRICES: usize = 6;
const MAIN_OUTPUTS: usize = 2;
const DEFAULT_HOST: &str = "192.168.1.113";
const DEFAULT_PORT: u16 = 10023;
#[derive(Clone, Copy)]
struct Theme {
    accent: Color32, accent_text: Color32, accent_hover: Color32, accent_soft: Color32,
    canvas: Color32, surface: Color32, surface_alt: Color32, outline: Color32,
    text_main: Color32, text_secondary: Color32, warning: Color32,
    meter_good: Color32, meter_caution: Color32, meter_clip: Color32,
    meter_track: Color32, fader_panel: Color32, fader_groove: Color32,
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

fn theme() -> Theme { ACTIVE_THEME.with(std::cell::Cell::get) }

#[derive(Clone, Debug)]
enum OscValue {
    Int(i32),
    Float(f32),
    String(String),
    Meters(Vec<f32>),
}

#[derive(Debug)]
enum Command {
    Connect(String, u16),
    Disconnect,
    RequestBusSends(usize),
    RequestEq(usize),
    RequestChannelProcessing(usize),
    RequestBusEq(usize),
    RequestFx(usize),
    SetFxType(usize, i32),
    Send(String, OscValue),
}

#[derive(Debug)]
enum Event {
    Status(String, bool),
    Message(String, OscValue),
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum StripKind {
    Input,
    AuxInput,
    FxReturn,
    Bus,
    Dca,
    Matrix,
    MainStereo,
    MainMono,
}

#[derive(Clone, Copy)]
struct EqBand {
    on: bool,
    kind: i32,
    frequency: f32,
    gain: f32,
    q: f32,
}

impl EqBand {
    fn new(index: usize) -> Self {
        Self {
            on: true,
            kind: 2,
            frequency: [0.20, 0.40, 0.62, 0.82, 0.50, 0.70][index],
            gain: 0.5,
            q: 0.5,
        }
    }
}

#[derive(Clone)]
struct BusEq {
    on: bool,
    seen: bool,
    bands: [EqBand; 6],
}

#[derive(Clone)]
struct FxSlot {
    effect_type: i32,
    type_seen: bool,
    source_left: i32,
    source_right: i32,
    source_seen: bool,
    parameters: [f32; 12],
    parameter_int: [bool; 12],
    parameters_seen: [bool; 12],
}

impl FxSlot {
    fn new() -> Self {
        Self {
            effect_type: 10,
            type_seen: false,
            source_left: 1,
            source_right: 1,
            source_seen: false,
            parameters: [0.0; 12],
            parameter_int: [false; 12],
            parameters_seen: [false; 12],
        }
    }
}

#[derive(Clone, Copy)]
struct FxFloatSpec {
    index: usize,
    label: &'static str,
    minimum: f32,
    maximum: f32,
    logarithmic: bool,
}

const HALL_REVERB_PARAMS: [FxFloatSpec; 12] = [
    FxFloatSpec { index: 0, label: "Pre-delay", minimum: 0.0, maximum: 200.0, logarithmic: false },
    FxFloatSpec { index: 1, label: "Decay", minimum: 0.2, maximum: 5.0, logarithmic: true },
    FxFloatSpec { index: 2, label: "Tamaño", minimum: 2.0, maximum: 100.0, logarithmic: false },
    FxFloatSpec { index: 3, label: "Damping", minimum: 1_000.0, maximum: 20_000.0, logarithmic: true },
    FxFloatSpec { index: 4, label: "Difusión", minimum: 1.0, maximum: 30.0, logarithmic: false },
    FxFloatSpec { index: 5, label: "Nivel", minimum: -12.0, maximum: 12.0, logarithmic: false },
    FxFloatSpec { index: 6, label: "Corte grave", minimum: 10.0, maximum: 500.0, logarithmic: true },
    FxFloatSpec { index: 7, label: "Corte agudo", minimum: 200.0, maximum: 20_000.0, logarithmic: true },
    FxFloatSpec { index: 8, label: "Bass multiplier", minimum: 0.5, maximum: 2.0, logarithmic: true },
    FxFloatSpec { index: 9, label: "Anchura", minimum: 0.0, maximum: 50.0, logarithmic: false },
    FxFloatSpec { index: 10, label: "Shape", minimum: 0.0, maximum: 250.0, logarithmic: false },
    FxFloatSpec { index: 11, label: "Modulación", minimum: 0.0, maximum: 100.0, logarithmic: false },
];

const PLATE_REVERB_PARAMS: [FxFloatSpec; 12] = [
    FxFloatSpec { index: 0, label: "Pre-delay", minimum: 0.0, maximum: 200.0, logarithmic: false },
    FxFloatSpec { index: 1, label: "Decay", minimum: 0.5, maximum: 10.0, logarithmic: true },
    FxFloatSpec { index: 2, label: "Tamaño", minimum: 2.0, maximum: 100.0, logarithmic: false },
    FxFloatSpec { index: 3, label: "Damping", minimum: 1_000.0, maximum: 20_000.0, logarithmic: true },
    FxFloatSpec { index: 4, label: "Difusión", minimum: 1.0, maximum: 30.0, logarithmic: false },
    FxFloatSpec { index: 5, label: "Nivel", minimum: -12.0, maximum: 12.0, logarithmic: false },
    FxFloatSpec { index: 6, label: "Corte grave", minimum: 10.0, maximum: 500.0, logarithmic: true },
    FxFloatSpec { index: 7, label: "Corte agudo", minimum: 200.0, maximum: 20_000.0, logarithmic: true },
    FxFloatSpec { index: 8, label: "Bass multiplier", minimum: 0.5, maximum: 2.0, logarithmic: true },
    FxFloatSpec { index: 9, label: "Crossover", minimum: 10.0, maximum: 500.0, logarithmic: true },
    FxFloatSpec { index: 10, label: "Modulación", minimum: 0.0, maximum: 50.0, logarithmic: false },
    FxFloatSpec { index: 11, label: "Velocidad de modulación", minimum: 0.0, maximum: 100.0, logarithmic: false },
];

const STEREO_CHORUS_PARAMS: [FxFloatSpec; 11] = [
    FxFloatSpec { index: 0, label: "Velocidad", minimum: 0.05, maximum: 5.0, logarithmic: true },
    FxFloatSpec { index: 1, label: "Profundidad L", minimum: 0.0, maximum: 100.0, logarithmic: false },
    FxFloatSpec { index: 2, label: "Profundidad R", minimum: 0.0, maximum: 100.0, logarithmic: false },
    FxFloatSpec { index: 3, label: "Delay L", minimum: 0.5, maximum: 50.0, logarithmic: true },
    FxFloatSpec { index: 4, label: "Delay R", minimum: 0.5, maximum: 50.0, logarithmic: true },
    FxFloatSpec { index: 5, label: "Mezcla", minimum: 0.0, maximum: 100.0, logarithmic: false },
    FxFloatSpec { index: 6, label: "Corte grave", minimum: 10.0, maximum: 500.0, logarithmic: true },
    FxFloatSpec { index: 7, label: "Corte agudo", minimum: 200.0, maximum: 20_000.0, logarithmic: true },
    FxFloatSpec { index: 8, label: "Fase", minimum: 0.0, maximum: 180.0, logarithmic: false },
    FxFloatSpec { index: 9, label: "Onda", minimum: 0.0, maximum: 100.0, logarithmic: false },
    FxFloatSpec { index: 10, label: "Anchura", minimum: 0.0, maximum: 100.0, logarithmic: false },
];

const STEREO_DELAY_PARAMS: [FxFloatSpec; 9] = [
    FxFloatSpec { index: 0, label: "Mezcla", minimum: 0.0, maximum: 100.0, logarithmic: false },
    FxFloatSpec { index: 1, label: "Tiempo", minimum: 1.0, maximum: 3_000.0, logarithmic: false },
    FxFloatSpec { index: 5, label: "Offset L/R", minimum: -100.0, maximum: 100.0, logarithmic: false },
    FxFloatSpec { index: 6, label: "Corte grave", minimum: 10.0, maximum: 500.0, logarithmic: true },
    FxFloatSpec { index: 7, label: "Corte agudo", minimum: 200.0, maximum: 20_000.0, logarithmic: true },
    FxFloatSpec { index: 8, label: "Corte grave feedback", minimum: 10.0, maximum: 500.0, logarithmic: true },
    FxFloatSpec { index: 9, label: "Feedback izquierdo", minimum: 0.0, maximum: 100.0, logarithmic: false },
    FxFloatSpec { index: 10, label: "Feedback derecho", minimum: 0.0, maximum: 100.0, logarithmic: false },
    FxFloatSpec { index: 11, label: "Corte agudo feedback", minimum: 200.0, maximum: 20_000.0, logarithmic: true },
];
const DLY_MODES: &[&str] = &["Stereo", "Cross", "Mono"];
const DLY_FACTORS: &[&str] = &["1/4", "3/8", "1/2", "2/3", "1", "4/3", "3/2", "2", "3"];

fn fx_float_from_raw(raw: f32, spec: FxFloatSpec) -> f32 {
    if spec.logarithmic {
        spec.minimum * (spec.maximum / spec.minimum).powf(raw.clamp(0.0, 1.0))
    } else {
        spec.minimum + raw.clamp(0.0, 1.0) * (spec.maximum - spec.minimum)
    }
}

fn fx_float_to_raw(value: f32, spec: FxFloatSpec) -> f32 {
    if spec.logarithmic {
        (value.clamp(spec.minimum, spec.maximum) / spec.minimum).ln()
            / (spec.maximum / spec.minimum).ln()
    } else {
        (value.clamp(spec.minimum, spec.maximum) - spec.minimum)
            / (spec.maximum - spec.minimum)
    }
}

fn fx_type_name(effect_type: i32) -> &'static str {
    match effect_type {
        0 => "Hall Reverb",
        5 => "Plate Reverb",
        10 => "Stereo Delay",
        13 => "Stereo Chorus",
        _ => "Otro algoritmo",
    }
}

fn fx_expected_parameters(effect_type: i32) -> usize {
    if effect_type == 13 { 11 } else { 12 }
}

impl BusEq {
    fn new() -> Self {
        Self {
            on: true,
            seen: false,
            bands: std::array::from_fn(EqBand::new),
        }
    }
}

#[derive(Clone)]
struct ChannelEq {
    eq_on: bool,
    hpf_on: bool,
    hpf: f32,
    seen: bool,
    bands: [EqBand; 4],
}

impl ChannelEq {
    fn new() -> Self {
        Self {
            eq_on: true,
            hpf_on: false,
            hpf: 0.35,
            seen: false,
            bands: std::array::from_fn(EqBand::new),
        }
    }
}

#[derive(Clone)]
struct EqPreset {
    name: String,
    built_in: bool,
    state: ChannelEq,
}

#[derive(Clone)]
struct ChannelPreset {
    name: String,
    eq: ChannelEq,
    processing: ChannelProcessing,
}

#[derive(Clone, Copy)]
struct GateState {
    on: bool,
    mode: i32,
    threshold: f32,
    range: f32,
    attack: f32,
    hold: f32,
    release: f32,
}

impl GateState {
    fn new() -> Self {
        Self {
            on: false,
            mode: 3,
            threshold: linear_to_raw(-40.0, -80.0, 0.0),
            range: linear_to_raw(30.0, 3.0, 60.0),
            attack: linear_to_raw(5.0, 0.0, 120.0),
            hold: logarithmic_to_raw(100.0, 0.02, 2_000.0),
            release: logarithmic_to_raw(200.0, 5.0, 4_000.0),
        }
    }
}

#[derive(Clone, Copy)]
struct DynamicsState {
    on: bool,
    mode: i32,
    detector: i32,
    envelope: i32,
    threshold: f32,
    ratio: i32,
    knee: f32,
    makeup: f32,
    attack: f32,
    hold: f32,
    release: f32,
    mix: f32,
    auto: bool,
}

impl DynamicsState {
    fn new() -> Self {
        Self {
            on: false,
            mode: 0,
            detector: 0,
            envelope: 0,
            threshold: linear_to_raw(-18.0, -60.0, 0.0),
            ratio: 3,
            knee: linear_to_raw(2.0, 0.0, 5.0),
            makeup: 0.0,
            attack: linear_to_raw(10.0, 0.0, 120.0),
            hold: logarithmic_to_raw(50.0, 0.02, 2_000.0),
            release: logarithmic_to_raw(150.0, 5.0, 4_000.0),
            mix: 1.0,
            auto: false,
        }
    }
}

#[derive(Clone, Copy)]
struct ChannelProcessing {
    seen: bool,
    trim: f32,
    invert: bool,
    pan: f32,
    dca_mask: i32,
    mute_mask: i32,
    gate: GateState,
    dynamics: DynamicsState,
}

impl ChannelProcessing {
    fn new() -> Self {
        Self {
            seen: false,
            trim: linear_to_raw(0.0, -18.0, 18.0),
            invert: false,
            pan: 0.5,
            dca_mask: 0,
            mute_mask: 0,
            gate: GateState::new(),
            dynamics: DynamicsState::new(),
        }
    }
}

#[derive(Clone)]
struct Strip {
    kind: StripKind,
    number: usize,
    name: String,
    color: i32,
    fader: f32,
    on: bool,
    solo: bool,
    seen: bool,
    meter: f32,
    meter_seen: bool,
    send_target: Option<usize>,
}

impl Strip {
    fn new(kind: StripKind, number: usize) -> Self {
        let label = match kind {
            StripKind::Input => format!("CH {number:02}"),
            StripKind::AuxInput => format!("AUX {number}"),
            StripKind::FxReturn => format!("FX {number}"),
            StripKind::Bus => format!("BUS {number:02}"),
            StripKind::Dca => format!("DCA {number}"),
            StripKind::Matrix => format!("MTX {number}"),
            StripKind::MainStereo => "MAIN LR".into(),
            StripKind::MainMono => "MONO/C".into(),
        };
        Self {
            kind,
            number,
            name: label,
            color: 0,
            fader: 0.75,
            on: true,
            solo: false,
            seen: false,
            meter: 0.0,
            meter_seen: false,
            send_target: None,
        }
    }

    fn name_path(&self) -> String {
        match self.kind {
            StripKind::Input => format!("/ch/{:02}/config/name", self.number),
            StripKind::AuxInput => format!("/auxin/{:02}/config/name", self.number),
            StripKind::FxReturn => format!("/fxrtn/{:02}/config/name", self.number),
            StripKind::Bus => format!("/bus/{:02}/config/name", self.number),
            StripKind::Dca => format!("/dca/{}/config/name", self.number),
            StripKind::Matrix => format!("/mtx/{:02}/config/name", self.number),
            StripKind::MainStereo => "/main/st/config/name".into(),
            StripKind::MainMono => "/main/m/config/name".into(),
        }
    }

    fn color_path(&self) -> String {
        match self.kind {
            StripKind::Input => format!("/ch/{:02}/config/color", self.number),
            StripKind::AuxInput => format!("/auxin/{:02}/config/color", self.number),
            StripKind::FxReturn => format!("/fxrtn/{:02}/config/color", self.number),
            StripKind::Bus => format!("/bus/{:02}/config/color", self.number),
            StripKind::Dca => format!("/dca/{}/config/color", self.number),
            StripKind::Matrix => format!("/mtx/{:02}/config/color", self.number),
            StripKind::MainStereo => "/main/st/config/color".into(),
            StripKind::MainMono => "/main/m/config/color".into(),
        }
    }

    fn short_label(&self) -> String {
        match self.kind {
            StripKind::Input => format!("CH {:02}", self.number),
            StripKind::AuxInput => format!("AUX {}", self.number),
            StripKind::FxReturn => format!("FX {}", self.number),
            StripKind::Bus => format!("BUS {:02}", self.number),
            StripKind::Dca => format!("DCA {}", self.number),
            StripKind::Matrix => format!("MTX {}", self.number),
            StripKind::MainStereo => "MAIN LR".into(),
            StripKind::MainMono => "MAIN C/M".into(),
        }
    }

    fn fader_path(&self) -> String {
        if let Some(bus) = self.send_target {
            return format!("/ch/{:02}/mix/{bus:02}/level", self.number);
        }
        match self.kind {
            StripKind::Input => format!("/ch/{:02}/mix/fader", self.number),
            StripKind::AuxInput => format!("/auxin/{:02}/mix/fader", self.number),
            StripKind::FxReturn => format!("/fxrtn/{:02}/mix/fader", self.number),
            StripKind::Bus => format!("/bus/{:02}/mix/fader", self.number),
            StripKind::Dca => format!("/dca/{}/fader", self.number),
            StripKind::Matrix => format!("/mtx/{:02}/mix/fader", self.number),
            StripKind::MainStereo => "/main/st/mix/fader".into(),
            StripKind::MainMono => "/main/m/mix/fader".into(),
        }
    }

    fn on_path(&self) -> String {
        if let Some(bus) = self.send_target {
            return format!("/ch/{:02}/mix/{bus:02}/on", self.number);
        }
        match self.kind {
            StripKind::Input => format!("/ch/{:02}/mix/on", self.number),
            StripKind::AuxInput => format!("/auxin/{:02}/mix/on", self.number),
            StripKind::FxReturn => format!("/fxrtn/{:02}/mix/on", self.number),
            StripKind::Bus => format!("/bus/{:02}/mix/on", self.number),
            StripKind::Dca => format!("/dca/{}/on", self.number),
            StripKind::Matrix => format!("/mtx/{:02}/mix/on", self.number),
            StripKind::MainStereo => "/main/st/mix/on".into(),
            StripKind::MainMono => "/main/m/mix/on".into(),
        }
    }

    fn solo_path(&self) -> Option<String> {
        let index = match self.kind {
            StripKind::Input => self.number,
            StripKind::AuxInput => CHANNELS + self.number,
            StripKind::FxReturn => CHANNELS + AUX_INPUTS + self.number,
            StripKind::Bus => CHANNELS + AUX_INPUTS + FX_RETURNS + self.number,
            StripKind::Matrix => CHANNELS + AUX_INPUTS + FX_RETURNS + BUSES + self.number,
            StripKind::MainStereo => 71,
            StripKind::MainMono => 72,
            StripKind::Dca => return None,
        };
        Some(format!("/-stat/solosw/{index:02}"))
    }
}

#[derive(Clone, Copy)]
struct UiSettings {
    ui_scale: f32,
    text_scale: f32,
    dark_theme: bool,
    channel_width: f32,
    fader_width: f32,
    fader_knob_diameter: f32,
    fader_height: f32,
    button_height: f32,
}

impl Default for UiSettings {
    fn default() -> Self {
        Self {
            ui_scale: 1.0,
            text_scale: 1.0,
            dark_theme: true,
            channel_width: 120.0,
            fader_width: 44.0,
            fader_knob_diameter: 48.0,
            fader_height: 220.0,
            button_height: 44.0,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Layer {
    Inputs,
    AuxIn,
    FxReturns,
    FxRack,
    Buses,
    Dca,
    MainMatrix,
    Ultranet,
    XlrOut,
    AuxOut,
}

impl Layer {
    fn label(self) -> &'static str {
        match self {
            Self::Inputs => "Canales",
            Self::AuxIn => "Entradas aux.",
            Self::FxReturns => "Retornos FX",
            Self::FxRack => "Rack FX",
            Self::Buses => "Buses / monitores",
            Self::Dca => "DCA",
            Self::MainMatrix => "Main y matrices",
            Self::Ultranet => "Ultranet P16",
            Self::XlrOut => "Salidas XLR",
            Self::AuxOut => "Salidas aux.",
        }
    }

    fn description(self) -> &'static str {
        match self {
            Self::Inputs => "32 canales de entrada · mezcla, mute/solo, EQ y procesado.",
            Self::AuxIn => "Entradas auxiliares · ajusta sus niveles y siléncialas desde aquí.",
            Self::FxReturns => "Retornos de efectos · mezcla el nivel de cada efecto en la salida.",
            Self::FxRack => "Configura las fuentes y parámetros de los procesadores FX 1–4.",
            Self::Buses => "Mezclas de monitores, grupos y envíos a buses.",
            Self::Dca => "Controla varios canales juntos sin cambiar su mezcla individual.",
            Self::MainMatrix => "Control de Main L/R, Mono/C y matrices.",
            Self::Ultranet => "Asigna las fuentes y niveles que reciben los dispositivos P16.",
            Self::XlrOut => "Configura las fuentes de las salidas físicas XLR.",
            Self::AuxOut => "Configura las fuentes de las salidas auxiliares.",
        }
    }

    fn range(self) -> std::ops::Range<usize> {
        match self {
            Self::Inputs => 0..CHANNELS,
            Self::AuxIn => CHANNELS..CHANNELS + AUX_INPUTS,
            Self::FxReturns => CHANNELS + AUX_INPUTS..CHANNELS + AUX_INPUTS + FX_RETURNS,
            Self::Buses => {
                CHANNELS + AUX_INPUTS + FX_RETURNS..CHANNELS + AUX_INPUTS + FX_RETURNS + BUSES
            }
            Self::Dca => {
                CHANNELS + AUX_INPUTS + FX_RETURNS + BUSES
                    ..CHANNELS + AUX_INPUTS + FX_RETURNS + BUSES + DCAS
            }
            Self::MainMatrix => {
                CHANNELS + AUX_INPUTS + FX_RETURNS + BUSES + DCAS
                    ..CHANNELS + AUX_INPUTS + FX_RETURNS + BUSES + DCAS + MATRICES + MAIN_OUTPUTS
            }
            Self::FxRack | Self::Ultranet | Self::XlrOut | Self::AuxOut => 0..0,
        }
    }
}

fn fx_source_name(source: i32) -> String {
    match source {
        0 => "Insert".into(),
        1..=16 => format!("Mix Bus {:02}", source),
        17 => "Main C / Mono".into(),
        _ => "Desconocido".into(),
    }
}

fn fx_enum_selected(slot: &FxSlot, index: usize, options: &[&str]) -> usize {
    if options.is_empty() { return 0; }
    let value = slot.parameters[index];
    let selected = if slot.parameter_int[index] || value > 1.0 {
        value.round() as usize
    } else {
        (value.clamp(0.0, 1.0) * (options.len() - 1) as f32).round() as usize
    };
    selected.min(options.len() - 1)
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum OutputKind {
    Xlr,
    Aux,
    Ultranet,
}

#[derive(Clone)]
struct OutputRoute {
    kind: OutputKind,
    number: usize,
    source: i32,
    tap: i32,
    invert: bool,
    seen: bool,
}

impl OutputRoute {
    fn new(kind: OutputKind, number: usize) -> Self {
        Self {
            kind,
            number,
            source: 0,
            tap: 8,
            invert: false,
            seen: false,
        }
    }
    fn source_path(&self) -> String {
        let family = match self.kind {
            OutputKind::Xlr => "main",
            OutputKind::Aux => "aux",
            OutputKind::Ultranet => "p16",
        };
        format!("/outputs/{family}/{:02}/src", self.number)
    }
    fn tap_path(&self) -> String {
        let family = match self.kind {
            OutputKind::Xlr => "main",
            OutputKind::Aux => "aux",
            OutputKind::Ultranet => "p16",
        };
        format!("/outputs/{family}/{:02}/pos", self.number)
    }
    fn invert_path(&self) -> String {
        let family = match self.kind {
            OutputKind::Xlr => "main",
            OutputKind::Aux => "aux",
            OutputKind::Ultranet => "p16",
        };
        format!("/outputs/{family}/{:02}/invert", self.number)
    }
    fn label(&self) -> String {
        match self.kind {
            OutputKind::Xlr => format!("XLR {:02}", self.number),
            OutputKind::Aux => format!("AUX OUT {:02}", self.number),
            OutputKind::Ultranet => format!("P16 {:02}", self.number),
        }
    }
}

fn all_routes() -> Vec<OutputRoute> {
    (1..=16)
        .map(|n| OutputRoute::new(OutputKind::Ultranet, n))
        .chain((1..=8).map(|n| OutputRoute::new(OutputKind::Xlr, n)))
        .chain((1..=6).map(|n| OutputRoute::new(OutputKind::Aux, n)))
        .collect()
}

fn output_source_name(value: i32) -> String {
    match value {
        0 => "OFF".into(),
        1 => "Main L".into(),
        2 => "Main R".into(),
        3 => "Main C/M".into(),
        4..=19 => format!("Mix Bus {:02}", value - 3),
        20..=25 => format!("Matrix {:02}", value - 19),
        26..=57 => format!("Direct Out CH {:02}", value - 25),
        58..=65 => format!("Direct Out Aux {}", value - 57),
        66..=73 => {
            let n = value - 66;
            format!(
                "Direct Out FX {}{}",
                n / 2 + 1,
                if n % 2 == 0 { "L" } else { "R" }
            )
        }
        74 => "Monitor L".into(),
        75 => "Monitor R".into(),
        76 => "Talkback".into(),
        _ => "Desconocido".into(),
    }
}

fn output_tap_name(value: i32) -> &'static str {
    match value {
        0 => "Input / LC",
        1 => "Input / LC + Mute",
        2 => "Pre EQ",
        3 => "Pre EQ + Mute",
        4 => "Post EQ",
        5 => "Post EQ + Mute",
        6 => "Pre Fader",
        7 => "Pre Fader + Mute",
        _ => "Post Fader",
    }
}

fn all_strips() -> Vec<Strip> {
    let mut strips = Vec::with_capacity(
        CHANNELS + AUX_INPUTS + FX_RETURNS + BUSES + DCAS + MATRICES + MAIN_OUTPUTS,
    );
    for (kind, count) in [
        (StripKind::Input, CHANNELS),
        (StripKind::AuxInput, AUX_INPUTS),
        (StripKind::FxReturn, FX_RETURNS),
        (StripKind::Bus, BUSES),
        (StripKind::Dca, DCAS),
        (StripKind::Matrix, MATRICES),
    ] {
        for number in 1..=count {
            strips.push(Strip::new(kind, number));
        }
    }
    strips.push(Strip::new(StripKind::MainStereo, 1));
    strips.push(Strip::new(StripKind::MainMono, 1));
    strips
}

fn x32_color_name(color: i32) -> &'static str {
    match color.rem_euclid(16) % 8 {
        0 => "Sin color",
        1 => "Rojo",
        2 => "Verde",
        3 => "Amarillo",
        4 => "Azul",
        5 => "Magenta",
        6 => "Cian",
        _ => "Blanco",
    }
}

fn x32_color_rgb(color: i32) -> Color32 {
    match color.rem_euclid(16) % 8 {
        0 => Color32::from_rgb(115, 126, 137),
        1 => Color32::from_rgb(210, 54, 54),
        2 => Color32::from_rgb(37, 143, 82),
        3 => Color32::from_rgb(190, 143, 0),
        4 => Color32::from_rgb(27, 105, 190),
        5 => Color32::from_rgb(172, 49, 142),
        6 => Color32::from_rgb(0, 139, 154),
        _ => Color32::from_rgb(132, 143, 153),
    }
}

fn x32_color_tint(color: i32) -> Color32 {
    if color.rem_euclid(16) % 8 == 0 {
        return theme().surface;
    }
    let foreground = x32_color_rgb(color);
    let background = theme().surface;
    let blend = |component: u8, base: u8| ((component as u16 * 12 + base as u16 * 88) / 100) as u8;
    Color32::from_rgb(blend(foreground.r(), background.r()), blend(foreground.g(), background.g()), blend(foreground.b(), background.b()))
}

fn settings_path() -> Option<PathBuf> {
    std::env::var_os("APPDATA")
        .or_else(|| std::env::var_os("LOCALAPPDATA"))
        .map(PathBuf::from)
        .map(|path| path.join("X32 Control Desk").join("settings.ini"))
}

fn load_ui_settings() -> UiSettings {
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

fn save_ui_settings(settings: UiSettings) {
    let Some(path) = settings_path() else { return };
    let Some(parent) = path.parent() else { return };
    if std::fs::create_dir_all(parent).is_err() {
        return;
    }
    let contents = format!(
        "ui_scale={:.2}\ntext_scale={:.2}\ndark_theme={}\nchannel_width={:.0}\nfader_width={:.0}\nfader_knob_diameter={:.0}\nfader_height={:.0}\nbutton_height={:.0}\n",
        settings.ui_scale, settings.text_scale, u8::from(settings.dark_theme), settings.channel_width, settings.fader_width, settings.fader_knob_diameter, settings.fader_height, settings.button_height,
    );
    let _ = std::fs::write(path, contents);
}

fn apply_strip_message(strip: &mut Strip, path: &str, value: &OscValue) -> bool {
    let matched = if path == strip.name_path() {
        if let OscValue::String(name) = value {
            strip.name = name.trim().chars().take(12).collect();
        }
        true
    } else if path == strip.color_path() {
        if let OscValue::Int(color) = value {
            strip.color = (*color).clamp(0, 15);
        }
        true
    } else if path == strip.fader_path() {
        if let OscValue::Float(level) = value {
            strip.fader = level.clamp(0.0, 1.0);
        }
        true
    } else if path == strip.on_path() {
        if let OscValue::Int(on) = value {
            strip.on = *on != 0;
        }
        true
    } else if strip.solo_path().as_deref() == Some(path) {
        if let OscValue::Int(solo) = value {
            strip.solo = *solo != 0;
        }
        true
    } else {
        false
    };
    if matched {
        strip.seen = true;
    }
    matched
}

fn osc_string(text: &str, output: &mut Vec<u8>) {
    output.extend_from_slice(text.as_bytes());
    output.push(0);
    while output.len() % 4 != 0 {
        output.push(0);
    }
}

fn encode_osc_args(address: &str, values: &[OscValue]) -> Vec<u8> {
    let mut packet = Vec::with_capacity(64);
    osc_string(address, &mut packet);
    let mut tags = String::from(",");
    for value in values {
        tags.push(match value {
            OscValue::Int(_) => 'i',
            OscValue::Float(_) => 'f',
            OscValue::String(_) => 's',
            OscValue::Meters(_) => 'b',
        });
    }
    osc_string(&tags, &mut packet);
    for value in values {
        match value {
            OscValue::Int(number) => packet.extend_from_slice(&number.to_be_bytes()),
            OscValue::Float(number) => packet.extend_from_slice(&number.to_be_bytes()),
            OscValue::String(text) => osc_string(text, &mut packet),
            OscValue::Meters(values) => {
                let mut blob = Vec::with_capacity(4 + values.len() * 4);
                blob.extend_from_slice(&(values.len() as u32).to_le_bytes());
                for value in values {
                    blob.extend_from_slice(&value.to_le_bytes());
                }
                packet.extend_from_slice(&(blob.len() as u32).to_be_bytes());
                packet.extend_from_slice(&blob);
                while packet.len() % 4 != 0 {
                    packet.push(0);
                }
            }
        }
    }
    packet
}

fn encode_osc(address: &str, value: Option<OscValue>) -> Vec<u8> {
    encode_osc_args(address, &value.into_iter().collect::<Vec<_>>())
}

fn read_osc_string(packet: &[u8], offset: &mut usize) -> Option<String> {
    if *offset >= packet.len() {
        return None;
    }
    let end = packet[*offset..].iter().position(|byte| *byte == 0)? + *offset;
    let value = String::from_utf8_lossy(&packet[*offset..end]).to_string();
    *offset = (end + 4) & !3;
    Some(value)
}

fn decode_osc(packet: &[u8]) -> Option<(String, OscValue)> {
    let mut offset = 0;
    let address = read_osc_string(packet, &mut offset)?;
    if !address.starts_with('/') {
        return None;
    }
    let tags = read_osc_string(packet, &mut offset)?;
    let first_tag = tags.chars().nth(1)?;
    let value = match first_tag {
        'i' if offset + 4 <= packet.len() => OscValue::Int(i32::from_be_bytes(
            packet[offset..offset + 4].try_into().ok()?,
        )),
        'f' if offset + 4 <= packet.len() => OscValue::Float(f32::from_be_bytes(
            packet[offset..offset + 4].try_into().ok()?,
        )),
        's' => OscValue::String(read_osc_string(packet, &mut offset)?),
        'b' if offset + 4 <= packet.len() => {
            let length = u32::from_be_bytes(packet[offset..offset + 4].try_into().ok()?) as usize;
            offset += 4;
            let blob = packet.get(offset..offset.checked_add(length)?)?;
            if blob.len() < 4 {
                return None;
            }
            let count = u32::from_le_bytes(blob[0..4].try_into().ok()?) as usize;
            if count > (blob.len() - 4) / 4 {
                return None;
            }
            let mut values = Vec::with_capacity(count);
            for chunk in blob[4..4 + count * 4].chunks_exact(4) {
                values.push(f32::from_le_bytes(chunk.try_into().ok()?));
            }
            OscValue::Meters(values)
        }
        'T' => OscValue::Int(1),
        'F' => OscValue::Int(0),
        _ => return None,
    };
    Some((address, value))
}

fn send_packet(socket: &UdpSocket, mixer: SocketAddr, address: &str, value: Option<OscValue>) {
    let _ = socket.send_to(&encode_osc(address, value), mixer);
}

fn send_meter_subscription(socket: &UdpSocket, mixer: SocketAddr, page: &str) {
    let packet = encode_osc_args(
        "/meters",
        &[OscValue::String(page.into()), OscValue::Int(2)],
    );
    let _ = socket.send_to(&packet, mixer);
}

fn probe_mixer(host: &str, port: u16) -> Result<(), String> {
    let mixer = format!("{host}:{port}")
        .to_socket_addrs()
        .map_err(|error| error.to_string())?
        .find(SocketAddr::is_ipv4)
        .ok_or_else(|| "No se pudo resolver la IP de la mesa".to_string())?;
    let socket = UdpSocket::bind("0.0.0.0:0").map_err(|error| error.to_string())?;
    socket
        .set_read_timeout(Some(Duration::from_millis(250)))
        .map_err(|error| error.to_string())?;
    println!(
        "Sondeando {mixer} desde {} (solo lectura)…",
        socket.local_addr().map_err(|error| error.to_string())?
    );
    for path in ["/info", "/status", "/ch/01/mix/fader"] {
        send_packet(&socket, mixer, path, None);
    }
    send_meter_subscription(&socket, mixer, "/meters/0");
    send_meter_subscription(&socket, mixer, "/meters/2");
    let until = Instant::now() + Duration::from_secs(3);
    let mut buffer = [0_u8; 2048];
    let mut replies = 0;
    while Instant::now() < until {
        match socket.recv_from(&mut buffer) {
            Ok((length, sender)) => {
                if let Some((path, value)) = decode_osc(&buffer[..length]) {
                    match &value {
                        OscValue::Meters(levels) => println!(
                            "Respuesta de {sender}: {path} = {} valores de medidor (CH1..3: {:?})",
                            levels.len(),
                            levels.iter().take(3).collect::<Vec<_>>()
                        ),
                        _ => println!("Respuesta de {sender}: {path} = {value:?}"),
                    }
                    replies += 1;
                }
            }
            Err(error) if matches!(error.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => {}
            Err(error) => return Err(format!("Error recibiendo OSC: {error}")),
        }
    }
    if replies == 0 {
        Err("La mesa no respondió. Comprueba que X32 Edit siga conectada, la red y el permiso de entrada UDP en el Firewall de Windows.".into())
    } else {
        println!("Prueba completada: {replies} respuesta(s) OSC. No se modificó ningún parámetro.");
        Ok(())
    }
}

fn request_all_state(socket: &UdpSocket, mixer: SocketAddr) {
    for strip in all_strips() {
        for path in [
            strip.name_path(),
            strip.color_path(),
            strip.fader_path(),
            strip.on_path(),
        ] {
            send_packet(socket, mixer, &path, None);
        }
        if let Some(path) = strip.solo_path() {
            send_packet(socket, mixer, &path, None);
        }
        thread::sleep(Duration::from_millis(2));
    }
    for route in all_routes() {
        for path in [route.source_path(), route.tap_path(), route.invert_path()] {
            send_packet(socket, mixer, &path, None);
        }
        thread::sleep(Duration::from_millis(2));
    }
}

fn request_bus_sends(socket: &UdpSocket, mixer: SocketAddr, bus: usize) {
    for channel in 1..=CHANNELS {
        for path in [
            format!("/ch/{channel:02}/mix/{bus:02}/level"),
            format!("/ch/{channel:02}/mix/{bus:02}/on"),
        ] {
            send_packet(socket, mixer, &path, None);
        }
        thread::sleep(Duration::from_millis(2));
    }
}

fn request_channel_eq(socket: &UdpSocket, mixer: SocketAddr, channel: usize) {
    let prefix = format!("/ch/{channel:02}");
    for path in [
        format!("{prefix}/eq/on"),
        format!("{prefix}/preamp/hpon"),
        format!("{prefix}/preamp/hpf"),
    ] {
        send_packet(socket, mixer, &path, None);
    }
    for band in 1..=4 {
        for parameter in ["on", "type", "f", "g", "q"] {
            let path = format!("{prefix}/eq/{band}/{parameter}");
            send_packet(socket, mixer, &path, None);
        }
    }
}

fn request_bus_eq(socket: &UdpSocket, mixer: SocketAddr, bus: usize) {
    let prefix = format!("/bus/{bus:02}/eq");
    send_packet(socket, mixer, &format!("{prefix}/on"), None);
    for band in 1..=6 {
        for parameter in ["on", "type", "f", "g", "q"] {
            send_packet(socket, mixer, &format!("{prefix}/{band}/{parameter}"), None);
        }
    }
}

fn apply_bus_eq_message(states: &mut [BusEq], bus: usize, path: &str, value: &OscValue) -> bool {
    let Some(state) = bus.checked_sub(1).and_then(|index| states.get_mut(index)) else {
        return false;
    };
    let prefix = format!("/bus/{bus:02}/eq/");
    let Some(relative) = path.strip_prefix(&prefix) else {
        return false;
    };
    let matched = if relative == "on" {
        if let OscValue::Int(on) = value {
            state.on = *on != 0;
        }
        true
    } else {
        let mut parts = relative.split('/');
        let Some(index) = parts
            .next()
            .and_then(|part| part.parse::<usize>().ok())
            .and_then(|n| n.checked_sub(1))
        else {
            return false;
        };
        let Some(parameter) = parts.next() else {
            return false;
        };
        if parts.next().is_some() {
            return false;
        }
        let Some(band) = state.bands.get_mut(index) else {
            return false;
        };
        match parameter {
            "on" => {
                if let OscValue::Int(on) = value {
                    band.on = *on != 0;
                }
                true
            }
            "type" => {
                if let OscValue::Int(kind) = value {
                    band.kind = (*kind).clamp(0, 5);
                }
                true
            }
            "f" => {
                if let OscValue::Float(raw) = value {
                    band.frequency = raw.clamp(0.0, 1.0);
                }
                true
            }
            "g" => {
                if let OscValue::Float(raw) = value {
                    band.gain = raw.clamp(0.0, 1.0);
                }
                true
            }
            "q" => {
                if let OscValue::Float(raw) = value {
                    band.q = raw.clamp(0.0, 1.0);
                }
                true
            }
            _ => false,
        }
    };
    if matched {
        state.seen = true;
    }
    matched
}

fn request_fx_slot(socket: &UdpSocket, mixer: SocketAddr, slot: usize) {
    if !(1..=FX_ENGINES).contains(&slot) { return; }
    let prefix = format!("/fx/{slot:02}");
    for path in [format!("{prefix}/type"), format!("{prefix}/source/l"), format!("{prefix}/source/r")] {
        send_packet(socket, mixer, &path, None);
    }
    for parameter in 1..=12 {
        send_packet(socket, mixer, &format!("{prefix}/par/{parameter:02}"), None);
    }
}

fn apply_fx_message(slots: &mut [FxSlot], path: &str, value: &OscValue) -> bool {
    let parts: Vec<&str> = path.split('/').filter(|part| !part.is_empty()).collect();
    if parts.len() < 3 || parts[0] != "fx" { return false; }
    let Some(slot_index) = parts[1].parse::<usize>().ok().and_then(|slot| slot.checked_sub(1)) else { return false; };
    let Some(slot) = slots.get_mut(slot_index).filter(|_| slot_index < FX_ENGINES) else { return false; };
    match parts.as_slice() {
        ["fx", _, "type"] => {
            if let OscValue::Int(effect_type) = value {
                if slot.effect_type != *effect_type { slot.parameters_seen = [false; 12]; }
                slot.effect_type = *effect_type;
                slot.type_seen = true;
                true
            } else { false }
        }
        ["fx", _, "source", "l"] => {
            if let OscValue::Int(source) = value { slot.source_left = (*source).clamp(0, 17); slot.source_seen = true; true } else { false }
        }
        ["fx", _, "source", "r"] => {
            if let OscValue::Int(source) = value { slot.source_right = (*source).clamp(0, 17); slot.source_seen = true; true } else { false }
        }
        ["fx", _, "par", parameter] => {
            let Some(index) = parameter.parse::<usize>().ok().and_then(|number| number.checked_sub(1)).filter(|index| *index < 12) else { return false; };
            match value {
                OscValue::Int(raw) => { slot.parameters[index] = *raw as f32; slot.parameter_int[index] = true; }
                OscValue::Float(raw) => { slot.parameters[index] = *raw; slot.parameter_int[index] = false; }
                _ => return false,
            }
            slot.parameters_seen[index] = true;
            true
        }
        _ => false,
    }
}

fn request_channel_processing(socket: &UdpSocket, mixer: SocketAddr, channel: usize) {
    let prefix = format!("/ch/{channel:02}");
    for path in [
        "preamp/trim",
        "preamp/invert",
        "mix/pan",
        "grp/dca",
        "grp/mute",
        "gate/on",
        "gate/mode",
        "gate/thr",
        "gate/range",
        "gate/attack",
        "gate/hold",
        "gate/release",
        "dyn/on",
        "dyn/mode",
        "dyn/det",
        "dyn/env",
        "dyn/thr",
        "dyn/ratio",
        "dyn/knee",
        "dyn/mgain",
        "dyn/attack",
        "dyn/hold",
        "dyn/release",
        "dyn/mix",
        "dyn/auto",
    ] {
        send_packet(socket, mixer, &format!("{prefix}/{path}"), None);
    }
}

fn apply_channel_processing_message(
    states: &mut [ChannelProcessing],
    channel: usize,
    path: &str,
    value: &OscValue,
) -> bool {
    let Some(state) = channel
        .checked_sub(1)
        .and_then(|index| states.get_mut(index))
    else {
        return false;
    };
    let prefix = format!("/ch/{channel:02}/");
    let Some(relative) = path.strip_prefix(&prefix) else {
        return false;
    };
    let matched = match relative {
        "preamp/trim" => {
            if let OscValue::Float(raw) = value {
                state.trim = raw.clamp(0.0, 1.0);
            }
            true
        }
        "preamp/invert" => {
            if let OscValue::Int(on) = value {
                state.invert = *on != 0;
            }
            true
        }
        "mix/pan" => {
            if let OscValue::Float(raw) = value {
                state.pan = raw.clamp(0.0, 1.0);
            }
            true
        }
        "grp/dca" => {
            if let OscValue::Int(mask) = value {
                state.dca_mask = *mask & 0xff;
            }
            true
        }
        "grp/mute" => {
            if let OscValue::Int(mask) = value {
                state.mute_mask = *mask & 0x3f;
            }
            true
        }
        "gate/on" => {
            if let OscValue::Int(on) = value {
                state.gate.on = *on != 0;
            }
            true
        }
        "gate/mode" => {
            if let OscValue::Int(mode) = value {
                state.gate.mode = (*mode).clamp(0, 4);
            }
            true
        }
        "gate/thr" => {
            if let OscValue::Float(raw) = value {
                state.gate.threshold = raw.clamp(0.0, 1.0);
            }
            true
        }
        "gate/range" => {
            if let OscValue::Float(raw) = value {
                state.gate.range = raw.clamp(0.0, 1.0);
            }
            true
        }
        "gate/attack" => {
            if let OscValue::Float(raw) = value {
                state.gate.attack = raw.clamp(0.0, 1.0);
            }
            true
        }
        "gate/hold" => {
            if let OscValue::Float(raw) = value {
                state.gate.hold = raw.clamp(0.0, 1.0);
            }
            true
        }
        "gate/release" => {
            if let OscValue::Float(raw) = value {
                state.gate.release = raw.clamp(0.0, 1.0);
            }
            true
        }
        "dyn/on" => {
            if let OscValue::Int(on) = value {
                state.dynamics.on = *on != 0;
            }
            true
        }
        "dyn/mode" => {
            if let OscValue::Int(mode) = value {
                state.dynamics.mode = (*mode).clamp(0, 1);
            }
            true
        }
        "dyn/det" => {
            if let OscValue::Int(detector) = value {
                state.dynamics.detector = (*detector).clamp(0, 1);
            }
            true
        }
        "dyn/env" => {
            if let OscValue::Int(envelope) = value {
                state.dynamics.envelope = (*envelope).clamp(0, 1);
            }
            true
        }
        "dyn/thr" => {
            if let OscValue::Float(raw) = value {
                state.dynamics.threshold = raw.clamp(0.0, 1.0);
            }
            true
        }
        "dyn/ratio" => {
            if let OscValue::Int(ratio) = value {
                state.dynamics.ratio = (*ratio).clamp(0, 11);
            }
            true
        }
        "dyn/knee" => {
            if let OscValue::Float(raw) = value {
                state.dynamics.knee = raw.clamp(0.0, 1.0);
            }
            true
        }
        "dyn/mgain" => {
            if let OscValue::Float(raw) = value {
                state.dynamics.makeup = raw.clamp(0.0, 1.0);
            }
            true
        }
        "dyn/attack" => {
            if let OscValue::Float(raw) = value {
                state.dynamics.attack = raw.clamp(0.0, 1.0);
            }
            true
        }
        "dyn/hold" => {
            if let OscValue::Float(raw) = value {
                state.dynamics.hold = raw.clamp(0.0, 1.0);
            }
            true
        }
        "dyn/release" => {
            if let OscValue::Float(raw) = value {
                state.dynamics.release = raw.clamp(0.0, 1.0);
            }
            true
        }
        "dyn/mix" => {
            if let OscValue::Float(raw) = value {
                state.dynamics.mix = raw.clamp(0.0, 1.0);
            }
            true
        }
        "dyn/auto" => {
            if let OscValue::Int(on) = value {
                state.dynamics.auto = *on != 0;
            }
            true
        }
        _ => false,
    };
    if matched {
        state.seen = true;
    }
    matched
}

fn linear_from_raw(raw: f32, minimum: f32, maximum: f32) -> f32 {
    minimum + raw.clamp(0.0, 1.0) * (maximum - minimum)
}

fn linear_to_raw(value: f32, minimum: f32, maximum: f32) -> f32 {
    ((value.clamp(minimum, maximum) - minimum) / (maximum - minimum)).clamp(0.0, 1.0)
}

fn logarithmic_from_raw(raw: f32, minimum: f32, maximum: f32) -> f32 {
    minimum * (maximum / minimum).powf(raw.clamp(0.0, 1.0))
}

fn logarithmic_to_raw(value: f32, minimum: f32, maximum: f32) -> f32 {
    (value.clamp(minimum, maximum) / minimum).ln() / (maximum / minimum).ln()
}

fn channel_eq_messages(channel: usize, state: &ChannelEq) -> Vec<(String, OscValue)> {
    let prefix = format!("/ch/{channel:02}");
    let mut messages = vec![
        (
            format!("{prefix}/eq/on"),
            OscValue::Int(i32::from(state.eq_on)),
        ),
        (
            format!("{prefix}/preamp/hpon"),
            OscValue::Int(i32::from(state.hpf_on)),
        ),
        (
            format!("{prefix}/preamp/hpf"),
            OscValue::Float(state.hpf.clamp(0.0, 1.0)),
        ),
    ];
    for (index, band) in state.bands.iter().enumerate() {
        let band_prefix = format!("{prefix}/eq/{}", index + 1);
        messages.extend([
            (
                format!("{band_prefix}/on"),
                OscValue::Int(i32::from(band.on)),
            ),
            (
                format!("{band_prefix}/type"),
                OscValue::Int(band.kind.clamp(0, 5)),
            ),
            (
                format!("{band_prefix}/f"),
                OscValue::Float(band.frequency.clamp(0.0, 1.0)),
            ),
            (
                format!("{band_prefix}/g"),
                OscValue::Float(band.gain.clamp(0.0, 1.0)),
            ),
            (
                format!("{band_prefix}/q"),
                OscValue::Float(band.q.clamp(0.0, 1.0)),
            ),
        ]);
    }
    messages
}

fn channel_processing_messages(
    channel: usize,
    state: &ChannelProcessing,
) -> Vec<(String, OscValue)> {
    let prefix = format!("/ch/{channel:02}");
    vec![
        (format!("{prefix}/preamp/trim"), OscValue::Float(state.trim)),
        (
            format!("{prefix}/preamp/invert"),
            OscValue::Int(i32::from(state.invert)),
        ),
        (format!("{prefix}/mix/pan"), OscValue::Float(state.pan)),
        (format!("{prefix}/grp/dca"), OscValue::Int(state.dca_mask)),
        (format!("{prefix}/grp/mute"), OscValue::Int(state.mute_mask)),
        (
            format!("{prefix}/gate/on"),
            OscValue::Int(i32::from(state.gate.on)),
        ),
        (
            format!("{prefix}/gate/mode"),
            OscValue::Int(state.gate.mode),
        ),
        (
            format!("{prefix}/gate/thr"),
            OscValue::Float(state.gate.threshold),
        ),
        (
            format!("{prefix}/gate/range"),
            OscValue::Float(state.gate.range),
        ),
        (
            format!("{prefix}/gate/attack"),
            OscValue::Float(state.gate.attack),
        ),
        (
            format!("{prefix}/gate/hold"),
            OscValue::Float(state.gate.hold),
        ),
        (
            format!("{prefix}/gate/release"),
            OscValue::Float(state.gate.release),
        ),
        (
            format!("{prefix}/dyn/on"),
            OscValue::Int(i32::from(state.dynamics.on)),
        ),
        (
            format!("{prefix}/dyn/mode"),
            OscValue::Int(state.dynamics.mode),
        ),
        (
            format!("{prefix}/dyn/det"),
            OscValue::Int(state.dynamics.detector),
        ),
        (
            format!("{prefix}/dyn/env"),
            OscValue::Int(state.dynamics.envelope),
        ),
        (
            format!("{prefix}/dyn/thr"),
            OscValue::Float(state.dynamics.threshold),
        ),
        (
            format!("{prefix}/dyn/ratio"),
            OscValue::Int(state.dynamics.ratio),
        ),
        (
            format!("{prefix}/dyn/knee"),
            OscValue::Float(state.dynamics.knee),
        ),
        (
            format!("{prefix}/dyn/mgain"),
            OscValue::Float(state.dynamics.makeup),
        ),
        (
            format!("{prefix}/dyn/attack"),
            OscValue::Float(state.dynamics.attack),
        ),
        (
            format!("{prefix}/dyn/hold"),
            OscValue::Float(state.dynamics.hold),
        ),
        (
            format!("{prefix}/dyn/release"),
            OscValue::Float(state.dynamics.release),
        ),
        (
            format!("{prefix}/dyn/mix"),
            OscValue::Float(state.dynamics.mix),
        ),
        (
            format!("{prefix}/dyn/auto"),
            OscValue::Int(i32::from(state.dynamics.auto)),
        ),
    ]
}

fn apply_channel_eq_message(
    states: &mut [ChannelEq],
    channel: usize,
    path: &str,
    value: &OscValue,
) -> bool {
    let Some(state) = channel
        .checked_sub(1)
        .and_then(|index| states.get_mut(index))
    else {
        return false;
    };
    let prefix = format!("/ch/{channel:02}/");
    let Some(relative) = path.strip_prefix(&prefix) else {
        return false;
    };
    let matched = match relative {
        "eq/on" => {
            if let OscValue::Int(on) = value {
                state.eq_on = *on != 0;
            }
            true
        }
        "preamp/hpon" => {
            if let OscValue::Int(on) = value {
                state.hpf_on = *on != 0;
            }
            true
        }
        "preamp/hpf" => {
            if let OscValue::Float(frequency) = value {
                state.hpf = frequency.clamp(0.0, 1.0);
            }
            true
        }
        _ => {
            let Some(remainder) = relative.strip_prefix("eq/") else {
                return false;
            };
            let mut parts = remainder.split('/');
            let Some(band_number) = parts.next().and_then(|part| part.parse::<usize>().ok()) else {
                return false;
            };
            let Some(parameter) = parts.next() else {
                return false;
            };
            if parts.next().is_some() {
                return false;
            }
            let Some(band) = band_number
                .checked_sub(1)
                .and_then(|index| state.bands.get_mut(index))
            else {
                return false;
            };
            match parameter {
                "on" => {
                    if let OscValue::Int(on) = value {
                        band.on = *on != 0;
                    }
                    true
                }
                "type" => {
                    if let OscValue::Int(kind) = value {
                        band.kind = (*kind).clamp(0, 5);
                    }
                    true
                }
                "f" => {
                    if let OscValue::Float(frequency) = value {
                        band.frequency = frequency.clamp(0.0, 1.0);
                    }
                    true
                }
                "g" => {
                    if let OscValue::Float(gain) = value {
                        band.gain = gain.clamp(0.0, 1.0);
                    }
                    true
                }
                "q" => {
                    if let OscValue::Float(q) = value {
                        band.q = q.clamp(0.0, 1.0);
                    }
                    true
                }
                _ => false,
            }
        }
    };
    if matched {
        state.seen = true;
    }
    matched
}

fn eq_frequency_from_raw(raw: f32, minimum: f32, maximum: f32) -> f32 {
    minimum * (maximum / minimum).powf(raw.clamp(0.0, 1.0))
}

fn eq_frequency_to_raw(frequency: f32, minimum: f32, maximum: f32) -> f32 {
    (frequency.clamp(minimum, maximum) / minimum).ln() / (maximum / minimum).ln()
}

fn eq_gain_from_raw(raw: f32) -> f32 {
    raw.clamp(0.0, 1.0) * 30.0 - 15.0
}

fn eq_gain_to_raw(gain: f32) -> f32 {
    (gain.clamp(-15.0, 15.0) + 15.0) / 30.0
}

fn eq_q_from_raw(raw: f32) -> f32 {
    10.0 * 0.03_f32.powf(raw.clamp(0.0, 1.0))
}

fn eq_q_to_raw(q: f32) -> f32 {
    (q.clamp(0.3, 10.0) / 10.0).ln() / 0.03_f32.ln()
}

fn eq_band_type_name(kind: i32) -> &'static str {
    match kind {
        0 => "Corte graves",
        1 => "Shelf graves",
        2 => "Parametrico",
        3 => "Vintage",
        4 => "Shelf agudos",
        5 => "Corte agudos",
        _ => "Parametrico",
    }
}

#[derive(Clone, Copy)]
enum EqGraphEdit {
    Band { index: usize, frequency: f32, gain: f32 },
    Hpf { frequency: f32 },
}

fn eq_x(frequency: f32, rect: egui::Rect) -> f32 {
    let t = eq_frequency_to_raw(frequency, 20.0, 20_000.0);
    rect.left() + t * rect.width()
}

fn eq_y(gain: f32, rect: egui::Rect) -> f32 {
    rect.center().y - gain.clamp(-18.0, 18.0) / 36.0 * rect.height()
}

fn eq_graph_gain_at(frequency: f32, bands: &[EqBand], hpf: Option<f32>) -> f32 {
    let mut gain = 0.0;
    if let Some(cutoff) = hpf {
        gain += -10.0 * (1.0 + (cutoff / frequency.max(1.0)).powi(2)).log10();
    }
    for band in bands.iter().filter(|band| band.on) {
        let center = eq_frequency_from_raw(band.frequency, 20.0, 20_000.0);
        let band_gain = eq_gain_from_raw(band.gain);
        if band.kind == 0 {
            gain += -10.0 * (1.0 + (center / frequency.max(1.0)).powi(2)).log10();
            continue;
        }
        if band.kind == 5 {
            gain += -10.0 * (1.0 + (frequency / center.max(1.0)).powi(2)).log10();
            continue;
        }
        let octaves = (frequency / center.max(1.0)).log2();
        let width = (0.72 / eq_q_from_raw(band.q).sqrt()).clamp(0.10, 1.25);
        let shape = (-0.5 * (octaves / width).powi(2)).exp();
        let contribution = match band.kind {
            1 => band_gain * (1.0 / (1.0 + (frequency / center.max(1.0)).powf(2.5))),
            4 => band_gain * (1.0 / (1.0 + (center / frequency.max(1.0)).powf(2.5))),
            _ => band_gain * shape,
        };
        gain += contribution;
    }
    gain.clamp(-24.0, 24.0)
}

fn draw_eq_graph(
    ui: &mut egui::Ui,
    bands: &[EqBand],
    hpf: Option<f32>,
    selected_band: usize,
    enabled: bool,
) -> (Option<EqGraphEdit>, Option<usize>) {
    let width = ui.available_width().max(420.0);
    let (outer, response) = ui.allocate_exact_size(
        Vec2::new(width, 258.0),
        egui::Sense::click_and_drag(),
    );
    let painter = ui.painter_at(outer);
    painter.rect_filled(outer, 9.0, Color32::from_rgb(32, 31, 30));
    let plot = egui::Rect::from_min_max(
        outer.min + Vec2::new(44.0, 12.0),
        outer.max - Vec2::new(12.0, 28.0),
    );
    let grid = theme().text_secondary;
    let labels = Color32::from_rgb(188, 203, 208);
    let freq_ticks = [20.0, 50.0, 100.0, 200.0, 500.0, 1_000.0, 2_000.0, 5_000.0, 10_000.0, 20_000.0];
    for db in [-18.0_f32, -12.0, -6.0, 0.0, 6.0, 12.0, 18.0] {
        let y = eq_y(db, plot);
        painter.line_segment(
            [egui::pos2(plot.left(), y), egui::pos2(plot.right(), y)],
            Stroke::new(if db == 0.0 { 1.5 } else { 0.8 }, if db == 0.0 { Color32::from_rgb(129, 158, 165) } else { grid }),
        );
        painter.text(
            egui::pos2(outer.left() + 5.0, y),
            Align2::LEFT_CENTER,
            format!("{db:+.0}"),
            egui::FontId::proportional(text_size(12.0)),
            labels,
        );
    }
    for frequency in freq_ticks {
        let x = eq_x(frequency, plot);
        painter.line_segment(
            [egui::pos2(x, plot.top()), egui::pos2(x, plot.bottom())],
            Stroke::new(0.8, grid),
        );
        let label = if frequency >= 1_000.0 { format!("{}k", (frequency / 1_000.0) as usize) } else { format!("{}", frequency as usize) };
        painter.text(
            egui::pos2(x, outer.bottom() - 13.0),
            Align2::CENTER_CENTER,
            label,
            egui::FontId::proportional(text_size(12.0)),
            labels,
        );
    }
    let active_hpf = hpf.filter(|_| true);
    let curve: Vec<egui::Pos2> = (0..240)
        .map(|step| {
            let t = step as f32 / 239.0;
            let frequency = eq_frequency_from_raw(t, 20.0, 20_000.0);
            egui::pos2(eq_x(frequency, plot), eq_y(if enabled { eq_graph_gain_at(frequency, bands, active_hpf) } else { 0.0 }, plot))
        })
        .collect();
    painter.add(egui::Shape::line(curve, Stroke::new(2.6, Color32::from_rgb(71, 220, 187))));

    let band_colors = [
        Color32::from_rgb(255, 195, 74), Color32::from_rgb(92, 176, 255),
        Color32::from_rgb(244, 115, 177), Color32::from_rgb(183, 142, 255),
        Color32::from_rgb(255, 133, 87), Color32::from_rgb(117, 218, 112),
    ];
    for (index, band) in bands.iter().enumerate() {
        let frequency = eq_frequency_from_raw(band.frequency, 20.0, 20_000.0);
        let gain = eq_gain_from_raw(band.gain);
        let center = egui::pos2(eq_x(frequency, plot), eq_y(gain, plot));
        let color = band_colors[index % band_colors.len()];
        painter.circle_filled(center, if index == selected_band { 9.0 } else { 7.0 }, color);
        painter.circle_stroke(center, if index == selected_band { 10.0 } else { 8.0 }, Stroke::new(1.5, Color32::WHITE));
        painter.text(center, Align2::CENTER_CENTER, (index + 1).to_string(), egui::FontId::proportional(text_size(12.0)), Color32::from_rgb(32, 31, 30));
    }
    if let Some(cutoff) = hpf {
        let center = egui::pos2(eq_x(cutoff, plot), eq_y(0.0, plot));
        painter.circle_filled(center, 7.0, Color32::from_rgb(235, 239, 242));
        painter.circle_stroke(center, 8.0, Stroke::new(2.0, theme().text_main));
        painter.text(center, Align2::CENTER_CENTER, "H", egui::FontId::proportional(text_size(12.0)), Color32::from_rgb(32, 31, 30));
    }

    let mut edit = None;
    let mut selected = None;
    if let Some(pointer) = response.interact_pointer_pos() {
        let nearest_band = bands.iter().enumerate()
            .map(|(index, band)| {
                let center = egui::pos2(
                    eq_x(eq_frequency_from_raw(band.frequency, 20.0, 20_000.0), plot),
                    eq_y(eq_gain_from_raw(band.gain), plot),
                );
                (index, center.distance(pointer))
            })
            .min_by(|a, b| a.1.total_cmp(&b.1));
        let hpf_node = hpf.map(|cutoff| (egui::pos2(eq_x(cutoff, plot), eq_y(0.0, plot)), 0.0_f32));
        let nearest_hpf = hpf_node.map(|(center, _)| center.distance(pointer));
        if response.clicked() || response.dragged() {
            if let Some((index, _distance)) = nearest_band.filter(|(_, distance)| *distance <= 22.0) {
                selected = Some(index);
                if response.dragged() {
                    let t = ((pointer.x - plot.left()) / plot.width()).clamp(0.0, 1.0);
                    let frequency = eq_frequency_from_raw(t, 20.0, 20_000.0);
                    let gain = (((plot.center().y - pointer.y) / plot.height()) * 36.0).clamp(-15.0, 15.0);
                    edit = Some(EqGraphEdit::Band { index, frequency, gain });
                }
            } else if hpf_node.is_some() && nearest_hpf.is_some_and(|distance| distance <= 22.0) {
                if response.dragged() {
                    let t = ((pointer.x - plot.left()) / plot.width()).clamp(0.0, 1.0);
                    edit = Some(EqGraphEdit::Hpf { frequency: eq_frequency_from_raw(t, 20.0, 20_000.0).clamp(20.0, 400.0) });
                }
            }
        }
        response.on_hover_text("Arrastra los puntos: horizontal = frecuencia; vertical = ganancia. Usa los controles numéricos para un ajuste preciso.");
    }
    (edit, selected)
}

fn make_eq_preset(
    name: &str,
    hpf: Option<f32>,
    bands: [(bool, i32, f32, f32, f32); 4],
) -> EqPreset {
    let mut state = ChannelEq::new();
    state.eq_on = true;
    state.hpf_on = hpf.is_some();
    state.hpf = eq_frequency_to_raw(hpf.unwrap_or(80.0), 20.0, 400.0);
    for (band, (on, kind, frequency, gain, q)) in state.bands.iter_mut().zip(bands) {
        band.on = on;
        band.kind = kind;
        band.frequency = eq_frequency_to_raw(frequency, 20.0, 20_000.0);
        band.gain = eq_gain_to_raw(gain);
        band.q = eq_q_to_raw(q);
    }
    EqPreset {
        name: name.into(),
        built_in: true,
        state,
    }
}

fn built_in_eq_presets() -> Vec<EqPreset> {
    let neutral = (true, 2, 1_000.0, 0.0, 1.0);
    vec![
        make_eq_preset(
            "Plano",
            None,
            [
                (true, 2, 100.0, 0.0, 1.0),
                (true, 2, 500.0, 0.0, 1.0),
                (true, 2, 3_000.0, 0.0, 1.0),
                (true, 2, 10_000.0, 0.0, 1.0),
            ],
        ),
        make_eq_preset(
            "Voz - punto de partida",
            Some(100.0),
            [
                (true, 2, 120.0, 0.0, 1.0),
                (true, 2, 280.0, -1.5, 1.0),
                (true, 2, 3_500.0, 1.5, 0.9),
                (true, 4, 10_000.0, 0.5, 0.7),
            ],
        ),
        make_eq_preset(
            "Coros - punto de partida",
            Some(120.0),
            [
                (true, 2, 150.0, 0.0, 1.0),
                (true, 2, 320.0, -1.0, 1.0),
                (true, 2, 4_000.0, 1.0, 0.9),
                (true, 4, 10_000.0, 0.5, 0.7),
            ],
        ),
        make_eq_preset(
            "Bombo - punto de partida",
            None,
            [
                (true, 1, 75.0, 1.0, 0.8),
                (true, 2, 280.0, -1.5, 1.1),
                (true, 2, 3_500.0, 1.0, 1.0),
                (true, 2, 9_000.0, 0.0, 1.0),
            ],
        ),
        make_eq_preset(
            "Caja - punto de partida",
            Some(90.0),
            [
                (true, 2, 180.0, 1.0, 0.9),
                (true, 2, 500.0, -1.5, 1.0),
                (true, 2, 3_000.0, 1.5, 0.9),
                (true, 4, 8_000.0, 0.5, 0.7),
            ],
        ),
        make_eq_preset(
            "Bajo - punto de partida",
            Some(35.0),
            [
                (true, 1, 80.0, 0.5, 0.8),
                (true, 2, 250.0, -1.0, 1.0),
                (true, 2, 800.0, 0.5, 1.0),
                (true, 2, 2_500.0, 0.5, 1.0),
            ],
        ),
        make_eq_preset(
            "Guitarra electrica - punto de partida",
            Some(90.0),
            [
                (true, 2, 120.0, 0.0, 1.0),
                (true, 2, 300.0, -1.0, 1.0),
                (true, 2, 2_500.0, 1.0, 0.9),
                (true, 2, 8_000.0, 0.0, 1.0),
            ],
        ),
        make_eq_preset(
            "Guitarra acustica - punto de partida",
            Some(90.0),
            [
                (true, 2, 150.0, 0.0, 1.0),
                (true, 2, 300.0, -1.0, 1.0),
                (true, 2, 3_000.0, 1.0, 0.9),
                (true, 4, 9_000.0, 0.5, 0.8),
            ],
        ),
        make_eq_preset(
            "Piano - punto de partida",
            Some(50.0),
            [
                (true, 2, 120.0, 0.0, 1.0),
                (true, 2, 300.0, -1.0, 1.0),
                (true, 2, 2_500.0, 0.5, 1.0),
                (true, 4, 8_000.0, 0.5, 0.8),
            ],
        ),
        make_eq_preset("Personalizado neutro", None, [neutral; 4]),
    ]
}

fn eq_presets_path() -> Option<PathBuf> {
    settings_path().map(|path| path.with_file_name("eq-presets.tsv"))
}

fn parse_bool(value: &str) -> Option<bool> {
    match value {
        "1" | "true" => Some(true),
        "0" | "false" => Some(false),
        _ => None,
    }
}

fn load_eq_presets() -> Vec<EqPreset> {
    let mut presets = built_in_eq_presets();
    let Some(path) = eq_presets_path() else {
        return presets;
    };
    let Ok(contents) = std::fs::read_to_string(path) else {
        return presets;
    };
    for line in contents.lines() {
        let fields: Vec<&str> = line.split('\t').collect();
        if fields.len() != 24 || fields[0].trim().is_empty() {
            continue;
        }
        let Some(eq_on) = parse_bool(fields[1]) else {
            continue;
        };
        let Some(hpf_on) = parse_bool(fields[2]) else {
            continue;
        };
        let Ok(hpf) = fields[3].parse::<f32>() else {
            continue;
        };
        let mut state = ChannelEq::new();
        state.eq_on = eq_on;
        state.hpf_on = hpf_on;
        state.hpf = hpf.clamp(0.0, 1.0);
        let mut valid = true;
        for (index, band) in state.bands.iter_mut().enumerate() {
            let offset = 4 + index * 5;
            let Some(on) = parse_bool(fields[offset]) else {
                valid = false;
                break;
            };
            let (Ok(kind), Ok(frequency), Ok(gain), Ok(q)) = (
                fields[offset + 1].parse::<i32>(),
                fields[offset + 2].parse::<f32>(),
                fields[offset + 3].parse::<f32>(),
                fields[offset + 4].parse::<f32>(),
            ) else {
                valid = false;
                break;
            };
            band.on = on;
            band.kind = kind.clamp(0, 5);
            band.frequency = frequency.clamp(0.0, 1.0);
            band.gain = gain.clamp(0.0, 1.0);
            band.q = q.clamp(0.0, 1.0);
        }
        if valid {
            presets.push(EqPreset {
                name: fields[0].to_owned(),
                built_in: false,
                state,
            });
        }
    }
    presets
}

fn save_custom_eq_presets(presets: &[EqPreset]) {
    let Some(path) = eq_presets_path() else {
        return;
    };
    let Some(parent) = path.parent() else { return };
    if std::fs::create_dir_all(parent).is_err() {
        return;
    }
    let mut contents = String::new();
    for preset in presets.iter().filter(|preset| !preset.built_in) {
        let clean_name = preset
            .name
            .replace(['\t', '\r', '\n'], " ")
            .trim()
            .to_owned();
        if clean_name.is_empty() {
            continue;
        }
        contents.push_str(&format!(
            "{}\t{}\t{}\t{:.6}",
            clean_name,
            u8::from(preset.state.eq_on),
            u8::from(preset.state.hpf_on),
            preset.state.hpf
        ));
        for band in preset.state.bands {
            contents.push_str(&format!(
                "\t{}\t{}\t{:.6}\t{:.6}\t{:.6}",
                u8::from(band.on),
                band.kind,
                band.frequency,
                band.gain,
                band.q
            ));
        }
        contents.push('\n');
    }
    let _ = std::fs::write(path, contents);
}

fn channel_presets_path() -> Option<PathBuf> {
    settings_path().map(|path| path.with_file_name("channel-presets.tsv"))
}

fn load_channel_presets() -> Vec<ChannelPreset> {
    let Some(path) = channel_presets_path() else {
        return Vec::new();
    };
    let Ok(contents) = std::fs::read_to_string(path) else {
        return Vec::new();
    };
    let mut presets = Vec::new();
    for line in contents.lines() {
        let fields: Vec<&str> = line.split('\t').collect();
        if fields.len() != 49 || fields[0].trim().is_empty() {
            continue;
        }
        let mut eq = ChannelEq::new();
        let Some(eq_on) = parse_bool(fields[1]) else {
            continue;
        };
        let Some(hpf_on) = parse_bool(fields[2]) else {
            continue;
        };
        let (Ok(hpf), Ok(trim), Some(invert), Ok(pan), Ok(dca_mask), Ok(mute_mask)) = (
            fields[3].parse::<f32>(),
            fields[24].parse::<f32>(),
            parse_bool(fields[25]),
            fields[26].parse::<f32>(),
            fields[27].parse::<i32>(),
            fields[28].parse::<i32>(),
        ) else {
            continue;
        };
        eq.eq_on = eq_on;
        eq.hpf_on = hpf_on;
        eq.hpf = hpf.clamp(0.0, 1.0);
        let mut valid = true;
        for (index, band) in eq.bands.iter_mut().enumerate() {
            let offset = 4 + index * 5;
            let Some(on) = parse_bool(fields[offset]) else {
                valid = false;
                break;
            };
            let (Ok(kind), Ok(frequency), Ok(gain), Ok(q)) = (
                fields[offset + 1].parse::<i32>(),
                fields[offset + 2].parse::<f32>(),
                fields[offset + 3].parse::<f32>(),
                fields[offset + 4].parse::<f32>(),
            ) else {
                valid = false;
                break;
            };
            band.on = on;
            band.kind = kind.clamp(0, 5);
            band.frequency = frequency.clamp(0.0, 1.0);
            band.gain = gain.clamp(0.0, 1.0);
            band.q = q.clamp(0.0, 1.0);
        }
        if !valid {
            continue;
        }

        let (
            Some(gate_on),
            Ok(gate_mode),
            Ok(gate_thr),
            Ok(gate_range),
            Ok(gate_attack),
            Ok(gate_hold),
            Ok(gate_release),
        ) = (
            parse_bool(fields[29]),
            fields[30].parse::<i32>(),
            fields[31].parse::<f32>(),
            fields[32].parse::<f32>(),
            fields[33].parse::<f32>(),
            fields[34].parse::<f32>(),
            fields[35].parse::<f32>(),
        )
        else {
            continue;
        };
        let (
            Some(dyn_on),
            Ok(dyn_mode),
            Ok(detector),
            Ok(envelope),
            Ok(dyn_thr),
            Ok(ratio),
            Ok(knee),
            Ok(makeup),
            Ok(dyn_attack),
            Ok(dyn_hold),
            Ok(dyn_release),
            Ok(mix),
            Some(auto),
        ) = (
            parse_bool(fields[36]),
            fields[37].parse::<i32>(),
            fields[38].parse::<i32>(),
            fields[39].parse::<i32>(),
            fields[40].parse::<f32>(),
            fields[41].parse::<i32>(),
            fields[42].parse::<f32>(),
            fields[43].parse::<f32>(),
            fields[44].parse::<f32>(),
            fields[45].parse::<f32>(),
            fields[46].parse::<f32>(),
            fields[47].parse::<f32>(),
            parse_bool(fields[48]),
        )
        else {
            continue;
        };
        let processing = ChannelProcessing {
            seen: false,
            trim: trim.clamp(0.0, 1.0),
            invert,
            pan: pan.clamp(0.0, 1.0),
            dca_mask: dca_mask & 0xff,
            mute_mask: mute_mask & 0x3f,
            gate: GateState {
                on: gate_on,
                mode: gate_mode.clamp(0, 4),
                threshold: gate_thr.clamp(0.0, 1.0),
                range: gate_range.clamp(0.0, 1.0),
                attack: gate_attack.clamp(0.0, 1.0),
                hold: gate_hold.clamp(0.0, 1.0),
                release: gate_release.clamp(0.0, 1.0),
            },
            dynamics: DynamicsState {
                on: dyn_on,
                mode: dyn_mode.clamp(0, 1),
                detector: detector.clamp(0, 1),
                envelope: envelope.clamp(0, 1),
                threshold: dyn_thr.clamp(0.0, 1.0),
                ratio: ratio.clamp(0, 11),
                knee: knee.clamp(0.0, 1.0),
                makeup: makeup.clamp(0.0, 1.0),
                attack: dyn_attack.clamp(0.0, 1.0),
                hold: dyn_hold.clamp(0.0, 1.0),
                release: dyn_release.clamp(0.0, 1.0),
                mix: mix.clamp(0.0, 1.0),
                auto,
            },
        };
        presets.push(ChannelPreset {
            name: fields[0].to_owned(),
            eq,
            processing,
        });
    }
    presets
}

fn save_channel_presets(presets: &[ChannelPreset]) {
    let Some(path) = channel_presets_path() else {
        return;
    };
    let Some(parent) = path.parent() else { return };
    if std::fs::create_dir_all(parent).is_err() {
        return;
    }
    let mut contents = String::new();
    for preset in presets {
        let name = preset
            .name
            .replace(['\t', '\r', '\n'], " ")
            .trim()
            .to_owned();
        if name.is_empty() {
            continue;
        }
        let eq = &preset.eq;
        let p = &preset.processing;
        contents.push_str(&format!(
            "{}\t{}\t{}\t{:.6}",
            name,
            u8::from(eq.eq_on),
            u8::from(eq.hpf_on),
            eq.hpf
        ));
        for band in eq.bands {
            contents.push_str(&format!(
                "\t{}\t{}\t{:.6}\t{:.6}\t{:.6}",
                u8::from(band.on),
                band.kind,
                band.frequency,
                band.gain,
                band.q
            ));
        }
        contents.push_str(&format!(
            "\t{:.6}\t{}\t{:.6}\t{}\t{}",
            p.trim,
            u8::from(p.invert),
            p.pan,
            p.dca_mask,
            p.mute_mask
        ));
        contents.push_str(&format!(
            "\t{}\t{}\t{:.6}\t{:.6}\t{:.6}\t{:.6}\t{:.6}",
            u8::from(p.gate.on),
            p.gate.mode,
            p.gate.threshold,
            p.gate.range,
            p.gate.attack,
            p.gate.hold,
            p.gate.release
        ));
        contents.push_str(&format!(
            "\t{}\t{}\t{}\t{}\t{:.6}\t{}\t{:.6}\t{:.6}\t{:.6}\t{:.6}\t{:.6}\t{:.6}\t{}\n",
            u8::from(p.dynamics.on),
            p.dynamics.mode,
            p.dynamics.detector,
            p.dynamics.envelope,
            p.dynamics.threshold,
            p.dynamics.ratio,
            p.dynamics.knee,
            p.dynamics.makeup,
            p.dynamics.attack,
            p.dynamics.hold,
            p.dynamics.release,
            p.dynamics.mix,
            u8::from(p.dynamics.auto)
        ));
    }
    let _ = std::fs::write(path, contents);
}

fn request_initial_state(socket: &UdpSocket, mixer: SocketAddr, events: &Sender<Event>) {
    send_packet(socket, mixer, "/xremote", None);
    request_all_state(socket, mixer);
    for slot in 1..=FX_ENGINES { request_fx_slot(socket, mixer, slot); }
    send_meter_subscription(socket, mixer, "/meters/0");
    send_meter_subscription(socket, mixer, "/meters/2");
    let _ = events.send(Event::Status(
        "Sincronizando controles y medidores…".into(),
        false,
    ));
}

fn network_worker(commands: Receiver<Command>, events: Sender<Event>) {
    let mut socket: Option<UdpSocket> = None;
    let mut mixer: Option<SocketAddr> = None;
    let mut last_heartbeat = Instant::now();
    let mut last_meter_subscribe = Instant::now();
    let mut last_full_sync = Instant::now();
    let mut waiting_since: Option<Instant> = None;
    let mut last_response: Option<Instant> = None;
    let mut buffer = [0_u8; 2048];

    loop {
        match commands.recv_timeout(Duration::from_millis(35)) {
            Ok(Command::Connect(host, port)) => {
                let address = format!("{host}:{port}")
                    .to_socket_addrs()
                    .ok()
                    .and_then(|mut items| items.find(SocketAddr::is_ipv4));
                match (address, UdpSocket::bind("0.0.0.0:0")) {
                    (Some(address), Ok(new_socket)) => {
                        let _ = new_socket.set_nonblocking(true);
                        socket = Some(new_socket);
                        mixer = Some(address);
                        last_heartbeat = Instant::now();
                        last_meter_subscribe = Instant::now();
                        last_full_sync = Instant::now();
                        waiting_since = Some(Instant::now());
                        last_response = None;
                        if let Some(sock) = socket.as_ref() {
                            request_initial_state(sock, address, &events);
                        }
                    }
                    (None, _) => {
                        socket = None;
                        mixer = None;
                        waiting_since = None;
                        last_response = None;
                        let _ = events.send(Event::Status("IP de la mesa no válida".into(), false));
                    }
                    (_, Err(error)) => {
                        socket = None;
                        mixer = None;
                        waiting_since = None;
                        last_response = None;
                        let _ = events.send(Event::Status(
                            format!("No se pudo abrir UDP: {error}"),
                            false,
                        ));
                    }
                }
            }
            Ok(Command::Disconnect) => {
                socket = None;
                mixer = None;
                waiting_since = None;
                last_response = None;
                let _ = events.send(Event::Status("Desconectada".into(), false));
            }
            Ok(Command::RequestBusSends(bus)) => {
                if (1..=BUSES).contains(&bus) {
                    if let (Some(sock), Some(address)) = (socket.as_ref(), mixer) {
                        request_bus_sends(sock, address, bus);
                    }
                }
            }
            Ok(Command::RequestEq(channel)) => {
                if (1..=CHANNELS).contains(&channel) {
                    if let (Some(sock), Some(address)) = (socket.as_ref(), mixer) {
                        request_channel_eq(sock, address, channel);
                    }
                }
            }
            Ok(Command::RequestChannelProcessing(channel)) => {
                if (1..=CHANNELS).contains(&channel) {
                    if let (Some(sock), Some(address)) = (socket.as_ref(), mixer) {
                        request_channel_processing(sock, address, channel);
                    }
                }
            }
            Ok(Command::RequestBusEq(bus)) => {
                if (1..=BUSES).contains(&bus) {
                    if let (Some(sock), Some(address)) = (socket.as_ref(), mixer) {
                        request_bus_eq(sock, address, bus);
                    }
                }
            }
            Ok(Command::RequestFx(slot)) => {
                if let (Some(sock), Some(address)) = (socket.as_ref(), mixer) {
                    request_fx_slot(sock, address, slot);
                }
            }
            Ok(Command::SetFxType(slot, effect_type)) => {
                if (1..=FX_ENGINES).contains(&slot) {
                    if let (Some(sock), Some(address)) = (socket.as_ref(), mixer) {
                        send_packet(sock, address, &format!("/fx/{slot:02}/type"), Some(OscValue::Int(effect_type)));
                        thread::sleep(Duration::from_millis(80));
                        request_fx_slot(sock, address, slot);
                    }
                }
            }
            Ok(Command::Send(path, value)) => {
                if let (Some(sock), Some(address)) = (socket.as_ref(), mixer) {
                    send_packet(sock, address, &path, Some(value));
                }
            }
            Err(RecvTimeoutError::Disconnected) => return,
            Err(RecvTimeoutError::Timeout) => {}
        }

        if let (Some(sock), Some(address)) = (socket.as_ref(), mixer) {
            loop {
                match sock.recv_from(&mut buffer) {
                    Ok((length, _source)) => {
                        if let Some((path, value)) = decode_osc(&buffer[..length]) {
                            waiting_since = None;
                            last_response = Some(Instant::now());
                            let _ = events.send(Event::Message(path, value));
                            let _ =
                                events.send(Event::Status(format!("Conectada · {address}"), true));
                        }
                    }
                    Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => break,
                    Err(_) => break,
                }
            }
            if last_heartbeat.elapsed() >= Duration::from_secs(8) {
                send_packet(sock, address, "/xremote", None);
                last_heartbeat = Instant::now();
            }
            if last_meter_subscribe.elapsed() >= Duration::from_secs(8) {
                send_meter_subscription(sock, address, "/meters/0");
                send_meter_subscription(sock, address, "/meters/2");
                last_meter_subscribe = Instant::now();
            }
            if last_full_sync.elapsed() >= Duration::from_secs(30) {
                request_all_state(sock, address);
                last_full_sync = Instant::now();
            }
            if waiting_since.is_some_and(|start| start.elapsed() >= Duration::from_secs(4)) {
                waiting_since = None;
                let _ = events.send(Event::Status(
                    "Sin respuesta OSC · revisa red/IP".into(),
                    false,
                ));
            }
            if last_response.is_some_and(|time| time.elapsed() >= Duration::from_secs(20)) {
                last_response = None;
                let _ = events.send(Event::Status("Se perdió la respuesta OSC".into(), false));
            }
        }
    }
}

struct X32App {
    strips: Vec<Strip>,
    channel_eq: Vec<ChannelEq>,
    bus_eq: Vec<BusEq>,
    fx_slots: Vec<FxSlot>,
    selected_fx_slot: usize,
    channel_processing: Vec<ChannelProcessing>,
    send_strips: Vec<Strip>,
    eq_presets: Vec<EqPreset>,
    selected_eq_preset: usize,
    selected_eq_band: usize,
    new_eq_preset_name: String,
    selected_bus_eq_band: usize,
    channel_presets: Vec<ChannelPreset>,
    selected_channel_preset: usize,
    new_channel_preset_name: String,
    routes: Vec<OutputRoute>,
    host: String,
    port: String,
    status: String,
    online: bool,
    layer: Layer,
    send_bus: usize,
    sends_on_fader: bool,
    settings: UiSettings,
    settings_open: bool,
    rename_target: Option<usize>,
    rename_draft: String,
    eq_open: Option<usize>,
    bus_eq_open: Option<usize>,
    selected_processing_channel: usize,
    preamp_open: Option<usize>,
    gate_open: Option<usize>,
    dynamics_open: Option<usize>,
    commands: Sender<Command>,
    events: Receiver<Event>,
    last_fader_send: Vec<Instant>,
    mute_groups: [bool; 6],
}

impl X32App {
    fn new() -> Self {
        let (command_tx, command_rx) = mpsc::channel();
        let (event_tx, event_rx) = mpsc::channel();
        thread::spawn(move || network_worker(command_rx, event_tx));
        let mut send_strips: Vec<Strip> = (1..=CHANNELS)
            .map(|number| Strip::new(StripKind::Input, number))
            .collect();
        for strip in &mut send_strips {
            strip.send_target = Some(1);
            strip.fader = 0.0;
            strip.on = false;
        }
        let strips = all_strips();
        let settings = load_ui_settings();
        let eq_presets = load_eq_presets();
        let channel_presets = load_channel_presets();
        Self {
            last_fader_send: vec![Instant::now(); strips.len() + send_strips.len()],
            mute_groups: [false; 6],
            strips,
            channel_eq: (0..CHANNELS).map(|_| ChannelEq::new()).collect(),
            bus_eq: (0..BUSES).map(|_| BusEq::new()).collect(),
            fx_slots: (0..FX_ENGINES).map(|_| FxSlot::new()).collect(),
            selected_fx_slot: 0,
            channel_processing: (0..CHANNELS).map(|_| ChannelProcessing::new()).collect(),
            send_strips,
            eq_presets,
            selected_eq_preset: 0,
            selected_eq_band: 0,
            new_eq_preset_name: String::new(),
            selected_bus_eq_band: 0,
            channel_presets,
            selected_channel_preset: 0,
            new_channel_preset_name: String::new(),
            routes: all_routes(),
            host: DEFAULT_HOST.into(),
            port: DEFAULT_PORT.to_string(),
            status: "Desconectada".into(),
            online: false,
            layer: Layer::Inputs,
            send_bus: 1,
            sends_on_fader: false,
            settings,
            settings_open: false,
            rename_target: None,
            rename_draft: String::new(),
            eq_open: None,
            bus_eq_open: None,
            selected_processing_channel: 0,
            preamp_open: None,
            gate_open: None,
            dynamics_open: None,
            commands: command_tx,
            events: event_rx,
        }
    }

    fn process_events(&mut self) {
        while let Ok(event) = self.events.try_recv() {
            match event {
                Event::Status(status, online) => {
                    self.status = status;
                    self.online = online;
                }
                Event::Message(path, value) => self.apply_message(&path, value),
            }
        }
    }

    fn apply_message(&mut self, path: &str, value: OscValue) {
        if let Some(group) = path.strip_prefix("/config/mute/").and_then(|n| n.parse::<usize>().ok()).filter(|n| (1..=6).contains(n)) {
            if let OscValue::Int(state) = &value {
                self.mute_groups[group - 1] = *state != 0;
            }
        }
        if let OscValue::Meters(values) = &value {
            match path {
                "/meters/0" => {
                    for strip in &mut self.strips {
                        let meter_index = match strip.kind {
                            StripKind::Input => Some(strip.number - 1),
                            StripKind::AuxInput => Some(CHANNELS + strip.number - 1),
                            StripKind::FxReturn => Some(CHANNELS + AUX_INPUTS + strip.number - 1),
                            StripKind::Bus => {
                                Some(CHANNELS + AUX_INPUTS + FX_RETURNS + strip.number - 1)
                            }
                            StripKind::Matrix => {
                                Some(CHANNELS + AUX_INPUTS + FX_RETURNS + BUSES + strip.number - 1)
                            }
                            _ => None,
                        };
                        if let Some(level) = meter_index.and_then(|index| values.get(index)) {
                            strip.meter = level.max(0.0);
                            strip.meter_seen = true;
                        }
                    }
                }
                "/meters/2" => {
                    for strip in &mut self.strips {
                        let meter_index = match strip.kind {
                            StripKind::Bus => Some(strip.number - 1),
                            StripKind::Matrix => Some(BUSES + strip.number - 1),
                            StripKind::MainStereo | StripKind::MainMono => None,
                            _ => continue,
                        };
                        if let Some(index) = meter_index {
                            if let Some(level) = values.get(index) {
                                strip.meter = level.max(0.0);
                                strip.meter_seen = true;
                            }
                        } else if strip.kind == StripKind::MainStereo {
                            if let (Some(left), Some(right)) = (values.get(22), values.get(23)) {
                                strip.meter = left.max(*right).max(0.0);
                                strip.meter_seen = true;
                            }
                        } else if let Some(level) = values.get(24) {
                            strip.meter = level.max(0.0);
                            strip.meter_seen = true;
                        }
                    }
                }
                _ => {}
            }
            return;
        }
        if let Some(channel) = path
            .strip_prefix("/ch/")
            .and_then(|rest| rest.get(..2))
            .and_then(|number| number.parse::<usize>().ok())
        {
            apply_channel_eq_message(&mut self.channel_eq, channel, path, &value);
            apply_channel_processing_message(&mut self.channel_processing, channel, path, &value);
        }
        if let Some(bus) = path
            .strip_prefix("/bus/")
            .and_then(|rest| rest.get(..2))
            .and_then(|number| number.parse::<usize>().ok())
        {
            apply_bus_eq_message(&mut self.bus_eq, bus, path, &value);
        }
        apply_fx_message(&mut self.fx_slots, path, &value);
        for route in &mut self.routes {
            let matched = if path == route.source_path() {
                if let OscValue::Int(source) = value {
                    route.source = source.clamp(0, 76);
                }
                true
            } else if path == route.tap_path() {
                if let OscValue::Int(tap) = value {
                    route.tap = tap.clamp(0, 8);
                }
                true
            } else if path == route.invert_path() {
                if let OscValue::Int(invert) = value {
                    route.invert = invert != 0;
                }
                true
            } else {
                false
            };
            if matched {
                route.seen = true;
            }
        }
        for strip in self.strips.iter_mut().chain(self.send_strips.iter_mut()) {
            apply_strip_message(strip, path, &value);
        }
    }

    fn connect(&mut self) {
        let host = self.host.trim().to_string();
        let port = self.port.trim().parse::<u16>().unwrap_or(DEFAULT_PORT);
        let _ = self.commands.send(Command::Connect(host, port));
        self.online = false;
        self.status = "Abriendo conexión OSC…".into();
    }

    fn rename_window(&mut self, ctx: &egui::Context) {
        let Some(index) = self.rename_target else { return };
        let Some((short_label, current_name, name_path)) = self
            .strips
            .get(index)
            .map(|strip| (strip.short_label(), strip.name.clone(), strip.name_path()))
        else {
            self.rename_target = None;
            return;
        };
        let mut open = true;
        let mut cancel_requested = false;
        let mut save_requested = false;
        egui::Window::new("Nombre del canal")
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .show(ctx, |ui| {
                ui.label(format!("{} · nombre visible en la mesa (máximo 12 caracteres)", short_label));
                ui.add(
                    egui::TextEdit::singleline(&mut self.rename_draft)
                        .desired_width(300.0)
                        .hint_text(&current_name),
                );
                self.rename_draft = self.rename_draft.chars().take(12).collect();
                ui.horizontal(|ui| {
                    ui.label(format!("{}/12", self.rename_draft.chars().count()));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui
                            .add_enabled(
                                self.online && !self.rename_draft.trim().is_empty(),
                                egui::Button::new("Guardar en X32")
                                    .fill(theme().accent)
                                    .corner_radius(8),
                            )
                            .clicked()
                        {
                            save_requested = true;
                        }
                        if ui.button("Cancelar").clicked() {
                            cancel_requested = true;
                        }
                    });
                });
                if !self.online {
                    ui.colored_label(theme().warning, "Conecta con la mesa para cambiar su nombre.");
                }
            });

        if save_requested {
            let name: String = self.rename_draft.trim().chars().take(12).collect();
            if let Some(strip) = self.strips.get_mut(index) {
                strip.name = name.clone();
            }
            let _ = self
                .commands
                .send(Command::Send(name_path, OscValue::String(name)));
            self.rename_target = None;
        } else if !open || cancel_requested {
            self.rename_target = None;
        }
    }

    fn fx_rack_ui(&mut self, ui: &mut egui::Ui) {
        ui.label(RichText::new("RACK DE EFECTOS").size(text_size(21.0)).strong().color(theme().text_main));
        ui.label(RichText::new("FX 1–4 · Delay estéreo y Hall Reverb · los retornos se mezclan en la capa FX RETURNS.").size(text_size(13.0)).color(theme().text_secondary));
        ui.add_space(12.0);

        ui.horizontal_wrapped(|ui| {
            for index in 0..FX_ENGINES {
                let selected = self.selected_fx_slot == index;
                let label = format!("FX {}{}", index + 1, if self.fx_slots[index].type_seen { "" } else { " ·" });
                if ui.add_sized([92.0, 46.0], egui::Button::new(RichText::new(label).strong()).fill(if selected { theme().accent } else { theme().surface }).corner_radius(8)).clicked() {
                    self.selected_fx_slot = index;
                    if self.online { let _ = self.commands.send(Command::RequestFx(index + 1)); }
                }
            }
        });

        let selected = self.selected_fx_slot.min(FX_ENGINES - 1);
        let slot_number = selected + 1;
        let connected = self.online;
        let commands = self.commands.clone();
        {
            let slot = &mut self.fx_slots[selected];
            ui.add_space(10.0);
            glass_frame(12, theme().surface).show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    let synced = slot.type_seen && slot.source_seen && slot.parameters_seen[..fx_expected_parameters(slot.effect_type)].iter().all(|seen| *seen);
                    let status = if synced { "Sincronizado" } else if connected { "Leyendo parámetros del slot" } else { "Desconectado · conecta la mesa para leer y controlar este slot" };
                    ui.label(RichText::new(status).color(if synced { theme().accent_text } else { theme().warning }));
                    if ui.add_enabled(connected, egui::Button::new("Leer slot de la mesa")).clicked() {
                        slot.parameters_seen = [false; 12];
                        slot.type_seen = false;
                        slot.source_seen = false;
                        let _ = commands.send(Command::RequestFx(slot_number));
                    }
                });

                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new("Efecto").strong());
                    let mut selected_type = slot.effect_type;
                    egui::ComboBox::from_id_salt(("fx_type", slot_number))
                        .selected_text(if slot.type_seen { fx_type_name(slot.effect_type) } else { "Selecciona o lee el slot" })
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut selected_type, 10, "Stereo Delay");
                            ui.selectable_value(&mut selected_type, 0, "Hall Reverb");
                            ui.selectable_value(&mut selected_type, 5, "Plate Reverb");
                            ui.selectable_value(&mut selected_type, 13, "Stereo Chorus");
                        });
                    if selected_type != slot.effect_type {
                        slot.effect_type = selected_type;
                        slot.type_seen = false;
                        slot.parameters_seen = [false; 12];
                        if connected { let _ = commands.send(Command::SetFxType(slot_number, selected_type)); }
                    }
                });

                ui.columns(2, |columns| {
                    let mut left = slot.source_left;
                    egui::ComboBox::from_id_salt(("fx_source", slot_number, "l"))
                        .selected_text(format!("Entrada L · {}", fx_source_name(left)))
                        .show_ui(&mut columns[0], |ui| {
                            for source in 0..=17 { ui.selectable_value(&mut left, source, fx_source_name(source)); }
                        });
                    if left != slot.source_left {
                        slot.source_left = left;
                        if connected { let _ = commands.send(Command::Send(format!("/fx/{slot_number:02}/source/l"), OscValue::Int(left))); }
                    }
                    let mut right = slot.source_right;
                    egui::ComboBox::from_id_salt(("fx_source", slot_number, "r"))
                        .selected_text(format!("Entrada R · {}", fx_source_name(right)))
                        .show_ui(&mut columns[1], |ui| {
                            for source in 0..=17 { ui.selectable_value(&mut right, source, fx_source_name(source)); }
                        });
                    if right != slot.source_right {
                        slot.source_right = right;
                        if connected { let _ = commands.send(Command::Send(format!("/fx/{slot_number:02}/source/r"), OscValue::Int(right))); }
                    }
                });

                ui.separator();
                let ready = slot.parameters_seen[..fx_expected_parameters(slot.effect_type)].iter().all(|seen| *seen);
                if slot.effect_type == 10 {
                    ui.label(RichText::new("STEREO DELAY").strong().color(theme().accent_text));
                    if !ready { ui.colored_label(theme().warning, "Lee el slot conectado antes de modificar parámetros."); }
                    ui.add_enabled_ui(ready, |ui| {
                        for (index, label, options) in [(2, "Modo", DLY_MODES), (3, "Factor L", DLY_FACTORS), (4, "Factor R", DLY_FACTORS)] {
                            let mut value = fx_enum_selected(slot, index, options);
                            let mut changed = false;
                            egui::ComboBox::from_id_salt(("fx_delay_enum", slot_number, index))
                                .selected_text(format!("{label}: {}", options[value]))
                                .show_ui(ui, |ui| {
                                    for (option_index, option) in options.iter().enumerate() {
                                        if ui.selectable_value(&mut value, option_index, *option).clicked() { changed = true; }
                                    }
                                });
                            if changed {
                                slot.parameters[index] = value as f32;
                                slot.parameter_int[index] = true;
                                if connected { let _ = commands.send(Command::Send(format!("/fx/{slot_number:02}/par/{:02}", index + 1), OscValue::Int(value as i32))); }
                            }
                        }
                        ui.columns(2, |columns| {
                            for (index, spec) in STEREO_DELAY_PARAMS.iter().enumerate() {
                                let mut value = fx_float_from_raw(slot.parameters[spec.index], *spec);
                                let suffix = if spec.label.contains("Corte") { " Hz" } else if spec.label == "Tiempo" { " ms" } else if spec.label == "Mezcla" || spec.label.starts_with("Feedback") || spec.label == "Offset L/R" { " %" } else { "" };
                                if columns[index % 2].add(egui::Slider::new(&mut value, spec.minimum..=spec.maximum).logarithmic(spec.logarithmic).suffix(suffix).text(spec.label)).changed() {
                                    slot.parameters[spec.index] = fx_float_to_raw(value, *spec);
                                    slot.parameter_int[spec.index] = false;
                                    if connected { let _ = commands.send(Command::Send(format!("/fx/{slot_number:02}/par/{:02}", spec.index + 1), OscValue::Float(slot.parameters[spec.index]))); }
                                }
                            }
                        });
                    });
                } else if slot.effect_type == 0 || slot.effect_type == 5 {
                    let specs = if slot.effect_type == 0 { HALL_REVERB_PARAMS } else { PLATE_REVERB_PARAMS };
                    ui.label(RichText::new(fx_type_name(slot.effect_type).to_uppercase()).strong().color(theme().accent_text));
                    if !ready { ui.colored_label(theme().warning, "Lee el slot conectado antes de modificar parámetros."); }
                    ui.add_enabled_ui(ready, |ui| {
                        ui.columns(2, |columns| {
                            for (index, spec) in specs.iter().enumerate() {
                                let mut value = fx_float_from_raw(slot.parameters[spec.index], *spec);
                                let suffix = if spec.label.contains("Corte") || spec.label == "Damping" { " Hz" } else if spec.label == "Pre-delay" { " ms" } else if spec.label == "Decay" { " s" } else if spec.label == "Nivel" { " dB" } else { "" };
                                if columns[index % 2].add(egui::Slider::new(&mut value, spec.minimum..=spec.maximum).logarithmic(spec.logarithmic).suffix(suffix).text(spec.label)).changed() {
                                    slot.parameters[spec.index] = fx_float_to_raw(value, *spec);
                                    slot.parameter_int[spec.index] = false;
                                    if connected { let _ = commands.send(Command::Send(format!("/fx/{slot_number:02}/par/{:02}", spec.index + 1), OscValue::Float(slot.parameters[spec.index]))); }
                                }
                            }
                        });
                    });
                } else if slot.effect_type == 13 {
                    ui.label(RichText::new("STEREO CHORUS").strong().color(theme().accent_text));
                    if !ready { ui.colored_label(theme().warning, "Lee el slot conectado antes de modificar parámetros."); }
                    ui.add_enabled_ui(ready, |ui| {
                        ui.columns(2, |columns| {
                            for (index, spec) in STEREO_CHORUS_PARAMS.iter().enumerate() {
                                let mut value = fx_float_from_raw(slot.parameters[spec.index], *spec);
                                let suffix = if spec.label.contains("Corte") { " Hz" } else if spec.label.starts_with("Delay") { " ms" } else if spec.label == "Velocidad" { " Hz" } else if spec.label.contains("Profundidad") || spec.label == "Mezcla" || spec.label == "Anchura" { " %" } else if spec.label == "Fase" { "°" } else { "" };
                                if columns[index % 2].add(egui::Slider::new(&mut value, spec.minimum..=spec.maximum).logarithmic(spec.logarithmic).suffix(suffix).text(spec.label)).changed() {
                                    slot.parameters[spec.index] = fx_float_to_raw(value, *spec);
                                    slot.parameter_int[spec.index] = false;
                                    if connected { let _ = commands.send(Command::Send(format!("/fx/{slot_number:02}/par/{:02}", spec.index + 1), OscValue::Float(slot.parameters[spec.index]))); }
                                }
                            }
                        });
                    });
                } else {
                    ui.colored_label(theme().warning, format!("{} (tipo {}). El editor incluye Stereo Delay, Hall/Plate Reverb y Stereo Chorus.", fx_type_name(slot.effect_type), slot.effect_type));
                }
            });
        }
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new("Los FX 1–4 se configuran aquí; los niveles de retorno y mute están en FX RETURNS.").size(text_size(14.0)).color(theme().text_secondary));
            if ui.button("Ir a FX RETURNS").clicked() { self.layer = Layer::FxReturns; }
        });
    }
    fn output_routes_ui(&mut self, ui: &mut egui::Ui) {
        let kind = match self.layer {
            Layer::Ultranet => OutputKind::Ultranet,
            Layer::XlrOut => OutputKind::Xlr,
            Layer::AuxOut => OutputKind::Aux,
            _ => return,
        };
        let (heading, description) = match kind {
            OutputKind::Ultranet => (
                "Ruteo Ultranet P16",
                "Asigna fuente, punto de toma y polaridad a cada una de las 16 salidas P16.",
            ),
            OutputKind::Xlr => (
                "Salidas analógicas XLR",
                "Asigna señales a las 8 salidas XLR traseras de la X32 Rack.",
            ),
            OutputKind::Aux => (
                "Salidas auxiliares",
                "Asigna señales a las 6 salidas físicas Aux Out de la mesa.",
            ),
        };
        ui.label(
            RichText::new(heading)
                .size(text_size(20.0))
                .strong()
                .color(theme().text_main),
        );
        ui.label(
            RichText::new(description)
                .size(text_size(13.0))
                .color(theme().text_secondary),
        );
        ui.add_space(10.0);
        let indices: Vec<usize> = self
            .routes
            .iter()
            .enumerate()
            .filter_map(|(index, route)| (route.kind == kind).then_some(index))
            .collect();
        let command_sender = self.commands.clone();
        let connected = self.online;
        for index in indices {
            let mut changed_source = None;
            let mut changed_tap = None;
            let mut changed_invert = None;
            let route = &mut self.routes[index];
            glass_frame(10, theme().surface).show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.label(
                        RichText::new(route.label())
                            .size(text_size(14.0))
                            .strong()
                            .color(Color32::from_rgb(36, 57, 64)),
                    );
                    ui.add_enabled_ui(connected, |ui| {
                        let before_source = route.source;
                        egui::ComboBox::from_id_salt((
                            "output_source",
                            route.kind as u8,
                            route.number,
                        ))
                        .width(230.0)
                        .selected_text(output_source_name(route.source))
                        .show_ui(ui, |ui| {
                            for source in 0..=76 {
                                ui.selectable_value(
                                    &mut route.source,
                                    source,
                                    output_source_name(source),
                                );
                            }
                        });
                        if before_source != route.source {
                            changed_source = Some(route.source);
                        }

                        let before_tap = route.tap;
                        egui::ComboBox::from_id_salt((
                            "output_tap",
                            route.kind as u8,
                            route.number,
                        ))
                        .width(170.0)
                        .selected_text(output_tap_name(route.tap))
                        .show_ui(ui, |ui| {
                            for tap in 0..=8 {
                                ui.selectable_value(&mut route.tap, tap, output_tap_name(tap));
                            }
                        });
                        if before_tap != route.tap {
                            changed_tap = Some(route.tap);
                        }

                        let before_invert = route.invert;
                        ui.checkbox(&mut route.invert, "Invertir");
                        if before_invert != route.invert {
                            changed_invert = Some(route.invert);
                        }
                    });
                });
            });
            if let Some(source) = changed_source {
                let _ =
                    command_sender.send(Command::Send(route.source_path(), OscValue::Int(source)));
            }
            if let Some(tap) = changed_tap {
                let _ = command_sender.send(Command::Send(route.tap_path(), OscValue::Int(tap)));
            }
            if let Some(invert) = changed_invert {
                let _ = command_sender.send(Command::Send(
                    route.invert_path(),
                    OscValue::Int(i32::from(invert)),
                ));
            }
        }
    }

    fn channel_strip(&mut self, ui: &mut egui::Ui, index: usize, send_mode: bool, available_height: f32) {
        let settings = self.settings;
        // Make room for the selected fader knob. Older saved channel widths
        // must not silently prevent the accessibility control from growing.
        let strip_width = settings
            .channel_width
            .clamp(60.0, 120.0)
            .max(settings.fader_knob_diameter * 1.25 + 40.0);
        let send_bus = self.send_bus;
        let strip_count = self.strips.len();
        let last_index = if send_mode {
            strip_count + index
        } else {
            index
        };
        let Some(last_send) = self.last_fader_send.get_mut(last_index) else {
            return;
        };
        let strips = if send_mode {
            &mut self.send_strips
        } else {
            &mut self.strips
        };
        let Some(channel) = strips.get_mut(index) else {
            return;
        };
        let name = if channel.name.trim().is_empty() {
            channel.short_label()
        } else {
            channel.name.clone()
        };
        let short_label = channel.short_label();
        let channel_color = channel.color;
        let connected = self.online;
        let compact = strip_width < 68.0;
        let button_height = settings.button_height.clamp(40.0, 72.0);
        let max_height = (available_height - button_height * 2.0 - 240.0).max(24.0);
        let meter_height = settings.fader_height.min(max_height).min(360.0);
        // egui computes a circular slider handle as 0.8 × widget width.
        // Widen the slider widget to reach the requested handle diameter while
        // keeping the rail itself visually thin via slider_rail_height.
        let available_fader_width = (strip_width - 40.0).max(16.0);
        let requested_fader_width = settings
            .fader_width
            .max(settings.fader_knob_diameter * 1.25);
        let fader_width = requested_fader_width
            .min(available_fader_width)
            .max(16.0);
        let fader_path = channel.fader_path();
        let on_path = channel.on_path();
        let color_path = channel.color_path();
        let solo_path = channel.solo_path();
        let channel_kind = channel.kind;
        let channel_number = channel.number;
        let show_eq_button =
            matches!(channel_kind, StripKind::Input | StripKind::Bus) && !send_mode;
        let mut open_eq = false;
        let mut open_bus_eq = false;
        let mut request_rename = false;
        let card = glass_frame(14, x32_color_tint(channel_color));
        let command_sender = self.commands.clone();
        card.show(ui, |ui| {
            ui.set_min_width(strip_width);
            ui.set_max_width(strip_width);
            ui.set_min_height(meter_height + button_height * 2.0 + 100.0);
            ui.vertical_centered(|ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(short_label)
                            .size(text_size(if compact { 12.0 } else { 13.0 }))
                            .color(theme().text_secondary),
                    );
                    let led = if channel.seen {
                        theme().accent
                    } else {
                        theme().outline
                    };
                    ui.add_space(if compact { 0.0 } else { 16.0 });
                    ui.painter().circle_filled(
                        ui.cursor().left_top() + Vec2::new(0.0, 6.0),
                        3.2,
                        led,
                    );
                });
                ui.add_space(8.0);
                let channel_title = if compact {
                        name.chars().take(6).collect::<String>()
                    } else {
                        name.clone()
                    };
                if ui
                    .add_sized(
                        [strip_width - 20.0, 38.0],
                        egui::Button::new(
                            RichText::new(channel_title)
                                .size(text_size(if compact { 12.0 } else { 14.0 }))
                                .strong()
                                .color(theme().text_main),
                        )
                        .fill(x32_color_tint(channel_color))
                        .stroke(Stroke::new(1.0, x32_color_rgb(channel_color)))
                        .corner_radius(8),
                    )
                    .on_hover_text("Editar el nombre del canal en la X32")
                    .clicked()
                    && !send_mode
                {
                    request_rename = true;
                }
                if !send_mode {
                    ui.add_space(4.0);
                    ui.add_enabled_ui(connected, |ui| {
                        ui.menu_button(
                            RichText::new(format!(
                                "●  {}{}",
                                x32_color_name(channel_color),
                                if channel_color >= 8 { " · inverso" } else { "" }
                            ))
                            .strong()
                            .color(theme().text_main),
                            |ui| {
                                ui.set_min_width(380.0);
                                ui.label("Color de scribble strip · se guarda en la mesa");
                                ui.add_space(4.0);
                                for row in 0..4 {
                                    ui.horizontal(|ui| {
                                        for color in row * 4..row * 4 + 4 {
                                            let label = format!(
                                                "● {}{}",
                                                x32_color_name(color),
                                                if color >= 8 { " · inv." } else { "" }
                                            );
                                            let color_button = ui.add_sized(
                                                [88.0, 38.0],
                                                egui::Button::new(
                                                    RichText::new(label)
                                                        .size(text_size(12.0))
                                                        .strong()
                                                        .color(theme().text_main),
                                                )
                                                .fill(x32_color_tint(color))
                                                .stroke(Stroke::new(
                                                    1.0,
                                                    x32_color_rgb(color),
                                                ))
                                                .corner_radius(7),
                                            );
                                            if color_button
                                                .on_hover_text(format!(
                                                    "Aplicar {} a este canal",
                                                    x32_color_name(color)
                                                ))
                                                .clicked()
                                            {
                                                channel.color = color;
                                                let _ = command_sender.send(Command::Send(
                                                    color_path.clone(),
                                                    OscValue::Int(color),
                                                ));
                                                ui.close();
                                            }
                                        }
                                    });
                                }
                            },
                        )
                        .response
                        .on_hover_text("Cambiar el color de este canal en la X32");
                    });
                    if !connected {
                        ui.label(RichText::new("Conecta para editar el color").size(text_size(12.0)).color(theme().warning));
                    }
                }
                if show_eq_button {
                    ui.add_space(6.0);
                    if ui
                        .add(
                            egui::Button::new(RichText::new("EQ").strong().color(theme().accent_text))
                                .corner_radius(7)
                                .min_size(Vec2::new(strip_width - 20.0, 38.0)),
                        )
                        .on_hover_text("Abrir EQ de este canal")
                        .clicked()
                    {
                        if channel_kind == StripKind::Input {
                            open_eq = true;
                        } else {
                            open_bus_eq = true;
                        }
                    }
                }
                ui.add_space(8.0);
                ui.separator();
                ui.add_space(5.0);
                let old_fader = channel.fader;
                let mut fader_finished = false;
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = if compact { 4.0 } else { 8.0 };
                    let meter_width = if compact { 6.0 } else { 8.0 };
                    let (meter_rect, _) = ui.allocate_exact_size(
                        Vec2::new(meter_width, meter_height),
                        egui::Sense::hover(),
                    );
                    let painter = ui.painter();
                    painter.rect_filled(meter_rect, 2.0, theme().meter_track);
                    let fraction = meter_fraction(channel.meter);
                    if fraction > 0.0 {
                        let fill_height = meter_rect.height() * fraction;
                        let fill_rect = egui::Rect::from_min_max(
                            egui::pos2(meter_rect.left(), meter_rect.bottom() - fill_height),
                            meter_rect.right_bottom(),
                        );
                        let db = meter_db(channel.meter).unwrap_or(-60.0);
                        let color = if db >= 0.0 {
                            theme().meter_clip
                        } else if db >= -6.0 {
                            theme().meter_caution
                        } else {
                            theme().meter_good
                        };
                        painter.rect_filled(fill_rect, 2.0, color);
                    }
                    let (fader_rect, _) = ui.allocate_exact_size(
                        Vec2::new(fader_width, meter_height),
                        egui::Sense::hover(),
                    );
                    let knob_diameter = settings
                        .fader_knob_diameter
                        .min(fader_rect.height() - 8.0)
                        .max(18.0);
                    let half_knob = knob_diameter * 0.5;
                    let knob_top = fader_rect.top() + half_knob;
                    let knob_bottom = fader_rect.bottom() - half_knob;
                    let fader_response = ui.interact(
                        fader_rect,
                        ui.make_persistent_id(("channel_fader", last_index)),
                        egui::Sense::click_and_drag(),
                    );
                    fader_finished = fader_response.drag_stopped()
                        || fader_response.clicked()
                        || fader_response.double_clicked();
                    if fader_response.clicked() {
                        fader_response.request_focus();
                    }
                    if fader_response.clicked() || fader_response.dragged() {
                        if let Some(pointer) = ui.input(|input| input.pointer.interact_pos()) {
                            channel.fader = ((knob_bottom - pointer.y)
                                / (knob_bottom - knob_top).max(1.0))
                                .clamp(0.0, 1.0);
                        }
                    } else if fader_response.has_focus() {
                        let adjustment = ui.input(|input| {
                            let step = if input.modifiers.shift { 0.05 } else { 0.01 };
                            if input.key_pressed(egui::Key::ArrowUp)
                                || input.key_pressed(egui::Key::ArrowRight)
                            {
                                Some(step)
                            } else if input.key_pressed(egui::Key::ArrowDown)
                                || input.key_pressed(egui::Key::ArrowLeft)
                            {
                                Some(-step)
                            } else {
                                None
                            }
                        });
                        if let Some(adjustment) = adjustment {
                            channel.fader = (channel.fader + adjustment).clamp(0.0, 1.0);
                        }
                    }
                    if fader_response.double_clicked() {
                        channel.fader = 0.75;
                    }
                    let knob_center = egui::pos2(
                        fader_rect.center().x,
                        egui::lerp(knob_bottom..=knob_top, channel.fader),
                    );
                    let painter = ui.painter();
                    painter.rect_filled(fader_rect, 8.0, theme().fader_panel);
                    painter.rect_stroke(
                        fader_rect,
                        8.0,
                        Stroke::new(1.0, theme().outline),
                        egui::StrokeKind::Inside,
                    );
                    let groove_width = 12.0_f32.min(fader_rect.width() - 8.0).max(8.0);
                    let groove_rect = egui::Rect::from_center_size(
                        fader_rect.center(),
                        Vec2::new(groove_width, (fader_rect.height() - 16.0).max(1.0)),
                    );
                    painter.rect_filled(groove_rect, groove_width * 0.5, theme().fader_groove);
                    let active_rect = egui::Rect::from_min_max(
                        egui::pos2(groove_rect.left(), knob_center.y),
                        groove_rect.right_bottom(),
                    );
                    painter.rect_filled(active_rect, groove_width * 0.5, theme().accent);
                    painter.circle_filled(knob_center, half_knob, Color32::WHITE);
                    painter.circle_stroke(
                        knob_center,
                        half_knob,
                        Stroke::new(
                            if fader_response.hovered() { 2.5 } else { 2.0 },
                            if fader_response.hovered() { theme().accent } else { theme().text_main },
                        ),
                    );
                });
                if connected
                    && (fader_finished || ((channel.fader - old_fader).abs() > 0.0005
                    && last_send.elapsed() >= Duration::from_millis(18)))
                {
                    *last_send = Instant::now();
                    let _ = command_sender.send(Command::Send(
                        fader_path.clone(),
                        OscValue::Float(channel.fader),
                    ));
                }
                ui.label(
                    RichText::new(
                        fader_db(channel.fader)
                            .map(|db| format!("{db:+.1} dB"))
                            .unwrap_or_else(|| "−∞".into()),
                    )
                    .monospace()
                    .size(text_size(12.0))
                    .color(theme().text_secondary),
                );
                ui.add_space(7.0);
                let mute_text = if send_mode {
                    if channel.on { "SEND" } else { "SEND OFF" }
                } else if compact {
                    "M"
                } else {
                    "MUTE"
                };
                let mute_fill = if send_mode && channel.on {
                    theme().meter_good
                } else if !send_mode && !channel.on {
                    theme().meter_clip
                } else {
                    theme().outline
                };
                let mute_text_color = if (send_mode && channel.on) || (!send_mode && !channel.on) {
                    Color32::WHITE
                } else {
                    Color32::from_rgb(36, 57, 64)
                };
                if ui
                    .add_enabled(
                        connected,
                        egui::Button::new(
                            RichText::new(mute_text)
                            .size(text_size(14.0))
                            .strong()
                            .color(mute_text_color),
                        )
                        .fill(mute_fill)
                        .corner_radius(7)
                        .min_size(Vec2::new(strip_width - 20.0, button_height)),
                    )
                    .on_hover_text(if send_mode {
                        format!("Activar o desactivar el envío al bus {send_bus:02}")
                    } else {
                        "Silenciar o activar este canal".into()
                    })
                    .clicked()
                {
                    channel.on = !channel.on;
                    let _ = command_sender.send(Command::Send(
                        on_path.clone(),
                        OscValue::Int(if channel.on { 1 } else { 0 }),
                    ));
                }
                let solo_fill = if channel.solo {
                    Color32::from_rgb(228, 172, 49)
                } else {
                    theme().outline
                };
                if let Some(solo_path) = solo_path {
                    if ui
                        .add_enabled(
                            connected,
                            egui::Button::new(
                                RichText::new(if compact { "S" } else { "SOLO" })
                                    .size(text_size(14.0))
                                    .strong()
                                    .color(Color32::from_rgb(36, 57, 64)),
                            )
                            .fill(solo_fill)
                            .corner_radius(7)
                            .min_size(Vec2::new(strip_width - 20.0, button_height)),
                        )
                        .on_hover_text("Activar o quitar solo en este canal")
                        .clicked()
                    {
                        channel.solo = !channel.solo;
                        let _ = command_sender.send(Command::Send(
                            solo_path,
                            OscValue::Int(if channel.solo { 1 } else { 0 }),
                        ));
                    }
                }
            });
        });
        if request_rename {
            self.rename_target = Some(index);
            self.rename_draft = name;
        }
        if open_eq {
            self.eq_open = Some(index);
            let _ = command_sender.send(Command::RequestEq(channel_number));
            let _ = command_sender.send(Command::RequestChannelProcessing(channel_number));
        }
        if open_bus_eq {
            self.bus_eq_open = Some(channel_number - 1);
            let _ = command_sender.send(Command::RequestBusEq(channel_number));
        }
    }

    fn bus_eq_window(&mut self, ctx: &egui::Context) {
        let Some(index) = self.bus_eq_open else { return; };
        let Some(bus_strip) = self.strips.iter().find(|strip| strip.kind == StripKind::Bus && strip.number == index + 1) else {
            self.bus_eq_open = None;
            return;
        };
        let title = format!("EQ de bus · {}", bus_strip.short_label());
        let bus_number = index + 1;
        let connected = self.online;
        let commands = self.commands.clone();
        let mut selected_band = self.selected_bus_eq_band.min(5);
        let mut keep_open = true;
        let state = &mut self.bus_eq[index];
        egui::Window::new(title)
            .open(&mut keep_open)
            .resizable(true)
            .default_size([900.0, 700.0])
            .min_width(560.0)
            .show(ctx, |ui| {
                ui.horizontal_wrapped(|ui| {
                    let sync_text = if state.seen { "Sincronizado con la mesa" } else { "Valores locales · aún sin sincronizar" };
                    ui.label(RichText::new(sync_text).color(if state.seen { theme().accent_text } else { theme().warning }));
                    if ui.add_enabled(connected, egui::Button::new("Leer de la mesa")).clicked() {
                        let _ = commands.send(Command::RequestBusEq(bus_number));
                    }
                });
                let old_on = state.on;
                ui.checkbox(&mut state.on, "Ecualizador activado");
                if old_on != state.on && connected {
                    let _ = commands.send(Command::Send(format!("/bus/{bus_number:02}/eq/on"), OscValue::Int(i32::from(state.on))));
                }
                ui.separator();
                ui.label(RichText::new("CURVA ESTIMADA · arrastra los puntos para ajustar").size(text_size(13.0)).strong().color(theme().accent_text));
                let (edit, selected) = draw_eq_graph(ui, &state.bands, None, selected_band, state.on);
                if let Some(selected) = selected { selected_band = selected; }
                if let Some(EqGraphEdit::Band { index, frequency, gain }) = edit {
                    if let Some(band) = state.bands.get_mut(index) {
                        band.frequency = eq_frequency_to_raw(frequency, 20.0, 20_000.0);
                        band.gain = eq_gain_to_raw(gain);
                        selected_band = index;
                        if connected {
                            let _ = commands.send(Command::Send(format!("/bus/{bus_number:02}/eq/{}/f", index + 1), OscValue::Float(band.frequency)));
                            let _ = commands.send(Command::Send(format!("/bus/{bus_number:02}/eq/{}/g", index + 1), OscValue::Float(band.gain)));
                        }
                    }
                }
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new("Selecciona banda").strong());
                    for band_index in 0..state.bands.len() {
                        if ui.selectable_label(selected_band == band_index, format!("Banda {}", band_index + 1)).clicked() {
                            selected_band = band_index;
                        }
                    }
                });
                let band = &mut state.bands[selected_band];
                glass_frame(12, theme().surface).show(ui, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.heading(format!("Banda {}", selected_band + 1));
                        let old = band.on;
                        ui.checkbox(&mut band.on, "Activa");
                        if old != band.on && connected {
                            let _ = commands.send(Command::Send(format!("/bus/{bus_number:02}/eq/{}/on", selected_band + 1), OscValue::Int(i32::from(band.on))));
                        }
                        let old = band.kind;
                        egui::ComboBox::from_id_salt(("bus_eq_type", bus_number, selected_band))
                            .selected_text(eq_band_type_name(band.kind))
                            .show_ui(ui, |ui| {
                                for kind in 0..=5 { ui.selectable_value(&mut band.kind, kind, eq_band_type_name(kind)); }
                            });
                        if old != band.kind && connected {
                            let _ = commands.send(Command::Send(format!("/bus/{bus_number:02}/eq/{}/type", selected_band + 1), OscValue::Int(band.kind)));
                        }
                    });
                    ui.columns(2, |columns| {
                        let mut frequency = eq_frequency_from_raw(band.frequency, 20.0, 20_000.0);
                        if columns[0].add(egui::Slider::new(&mut frequency, 20.0..=20_000.0).logarithmic(true).suffix(" Hz").text("Frecuencia")).changed() {
                            band.frequency = eq_frequency_to_raw(frequency, 20.0, 20_000.0);
                            if connected { let _ = commands.send(Command::Send(format!("/bus/{bus_number:02}/eq/{}/f", selected_band + 1), OscValue::Float(band.frequency))); }
                        }
                        let mut gain = eq_gain_from_raw(band.gain);
                        if columns[1].add(egui::Slider::new(&mut gain, -15.0..=15.0).step_by(0.25).suffix(" dB").text("Ganancia")).changed() {
                            band.gain = eq_gain_to_raw(gain);
                            if connected { let _ = commands.send(Command::Send(format!("/bus/{bus_number:02}/eq/{}/g", selected_band + 1), OscValue::Float(band.gain))); }
                        }
                    });
                    let mut q = eq_q_from_raw(band.q);
                    if ui.add(egui::Slider::new(&mut q, 0.3..=10.0).logarithmic(true).suffix(" Q").text("Anchura")).changed() {
                        band.q = eq_q_to_raw(q);
                        if connected { let _ = commands.send(Command::Send(format!("/bus/{bus_number:02}/eq/{}/q", selected_band + 1), OscValue::Float(band.q))); }
                    }
                });
            });
        if !keep_open { self.bus_eq_open = None; }
        self.selected_bus_eq_band = selected_band;
    }
    fn preamp_window(&mut self, ctx: &egui::Context) {
        let Some(index) = self.preamp_open else {
            return;
        };
        let Some(channel) = self.strips.get(index) else {
            self.preamp_open = None;
            return;
        };
        let channel_number = channel.number;
        let title = format!(
            "CANAL / PREAMP - {} - {}",
            channel.short_label(),
            channel.name
        );
        let connected = self.online;
        let commands = self.commands.clone();
        let mut keep_open = true;
        let process = &mut self.channel_processing[index];
        egui::Window::new(title).open(&mut keep_open).resizable(true).default_width(430.0).show(ctx, |ui| {
            ui.label("Trim digital (solo tiene efecto en fuentes digitales)");
            let mut trim = linear_from_raw(process.trim, -18.0, 18.0);
            let old_trim = trim;
            ui.add(egui::Slider::new(&mut trim, -18.0..=18.0).step_by(0.25).suffix(" dB").text("Trim"));
            if (trim - old_trim).abs() > 0.001 {
                process.trim = linear_to_raw(trim, -18.0, 18.0);
                if connected { let _ = commands.send(Command::Send(format!("/ch/{channel_number:02}/preamp/trim"), OscValue::Float(process.trim))); }
            }
            let old_invert = process.invert;
            ui.checkbox(&mut process.invert, "Invertir polaridad");
            if old_invert != process.invert && connected {
                let _ = commands.send(Command::Send(format!("/ch/{channel_number:02}/preamp/invert"), OscValue::Int(i32::from(process.invert))));
            }
            let mut pan = linear_from_raw(process.pan, -100.0, 100.0);
            let old_pan = pan;
            ui.add(egui::Slider::new(&mut pan, -100.0..=100.0).step_by(2.0).text("Panorama").custom_formatter(|value, _| if value.abs() < 1.0 { "Centro".into() } else if value < 0.0 { format!("L {:.0}%", value.abs()) } else { format!("R {:.0}%", value) }));
            if (pan - old_pan).abs() > 0.01 {
                process.pan = linear_to_raw(pan, -100.0, 100.0);
                if connected { let _ = commands.send(Command::Send(format!("/ch/{channel_number:02}/mix/pan"), OscValue::Float(process.pan))); }
            }
            ui.separator();
            ui.label(RichText::new("ASIGNACION A GRUPOS").strong().color(theme().accent_text));
            ui.horizontal_wrapped(|ui| {
                for group in 0..DCAS {
                    let bit = 1_i32 << group;
                    let mut assigned = process.dca_mask & bit != 0;
                    if ui.checkbox(&mut assigned, format!("DCA {}", group + 1)).changed() {
                        if assigned { process.dca_mask |= bit; } else { process.dca_mask &= !bit; }
                        if connected { let _ = commands.send(Command::Send(format!("/ch/{channel_number:02}/grp/dca"), OscValue::Int(process.dca_mask))); }
                    }
                }
            });
            ui.horizontal_wrapped(|ui| {
                for group in 0..6 {
                    let bit = 1_i32 << group;
                    let mut assigned = process.mute_mask & bit != 0;
                    if ui.checkbox(&mut assigned, format!("Mute Group {}", group + 1)).changed() {
                        if assigned { process.mute_mask |= bit; } else { process.mute_mask &= !bit; }
                        if connected { let _ = commands.send(Command::Send(format!("/ch/{channel_number:02}/grp/mute"), OscValue::Int(process.mute_mask))); }
                    }
                }
            });
            ui.separator();
            ui.label("La ganancia analógica y +48 V dependen del preamplificador físico asociado al canal. Se dejan fuera de esta pantalla para evitar cambiar una entrada equivocada.");
            if !process.seen { ui.colored_label(theme().warning, "Aún no se han leído valores de la mesa."); }
        });
        if !keep_open {
            self.preamp_open = None;
        }
    }

    fn gate_window(&mut self, ctx: &egui::Context) {
        let Some(index) = self.gate_open else { return };
        let Some(channel) = self.strips.get(index) else {
            self.gate_open = None;
            return;
        };
        let channel_number = channel.number;
        let title = format!("GATE - {} - {}", channel.short_label(), channel.name);
        let connected = self.online;
        let commands = self.commands.clone();
        let mut keep_open = true;
        let process_seen = self.channel_processing[index].seen;
        let gate = &mut self.channel_processing[index].gate;
        egui::Window::new(title).open(&mut keep_open).resizable(true).default_width(490.0).show(ctx, |ui| {
            let old_on = gate.on;
            ui.checkbox(&mut gate.on, "Gate activado");
            if old_on != gate.on && connected { let _ = commands.send(Command::Send(format!("/ch/{channel_number:02}/gate/on"), OscValue::Int(i32::from(gate.on)))); }

            let modes = ["Expander 2:1", "Expander 3:1", "Expander 4:1", "Gate", "Duck"];
            let old_mode = gate.mode;
            egui::ComboBox::from_id_salt(("gate_mode", channel_number)).selected_text(modes[gate.mode.clamp(0, 4) as usize]).show_ui(ui, |ui| {
                for (value, label) in modes.iter().enumerate() { ui.selectable_value(&mut gate.mode, value as i32, *label); }
            });
            if old_mode != gate.mode && connected { let _ = commands.send(Command::Send(format!("/ch/{channel_number:02}/gate/mode"), OscValue::Int(gate.mode))); }

            let mut threshold = linear_from_raw(gate.threshold, -80.0, 0.0);
            let old = threshold;
            ui.add(egui::Slider::new(&mut threshold, -80.0..=0.0).step_by(0.5).suffix(" dB").text("Umbral"));
            if (threshold - old).abs() > 0.001 { gate.threshold = linear_to_raw(threshold, -80.0, 0.0); if connected { let _ = commands.send(Command::Send(format!("/ch/{channel_number:02}/gate/thr"), OscValue::Float(gate.threshold))); } }

            let mut range = linear_from_raw(gate.range, 3.0, 60.0); let old = range;
            ui.add(egui::Slider::new(&mut range, 3.0..=60.0).suffix(" dB").text("Range"));
            if (range - old).abs() > 0.001 { gate.range = linear_to_raw(range, 3.0, 60.0); if connected { let _ = commands.send(Command::Send(format!("/ch/{channel_number:02}/gate/range"), OscValue::Float(gate.range))); } }

            let mut attack = linear_from_raw(gate.attack, 0.0, 120.0); let old = attack;
            ui.add(egui::Slider::new(&mut attack, 0.0..=120.0).suffix(" ms").text("Ataque"));
            if (attack - old).abs() > 0.001 { gate.attack = linear_to_raw(attack, 0.0, 120.0); if connected { let _ = commands.send(Command::Send(format!("/ch/{channel_number:02}/gate/attack"), OscValue::Float(gate.attack))); } }

            let mut hold = logarithmic_from_raw(gate.hold, 0.02, 2_000.0); let old = hold;
            ui.add(egui::Slider::new(&mut hold, 0.02..=2_000.0).logarithmic(true).suffix(" ms").text("Hold"));
            if (hold - old).abs() > 0.001 { gate.hold = logarithmic_to_raw(hold, 0.02, 2_000.0); if connected { let _ = commands.send(Command::Send(format!("/ch/{channel_number:02}/gate/hold"), OscValue::Float(gate.hold))); } }

            let mut release = logarithmic_from_raw(gate.release, 5.0, 4_000.0); let old = release;
            ui.add(egui::Slider::new(&mut release, 5.0..=4_000.0).logarithmic(true).suffix(" ms").text("Release"));
            if (release - old).abs() > 0.001 { gate.release = logarithmic_to_raw(release, 5.0, 4_000.0); if connected { let _ = commands.send(Command::Send(format!("/ch/{channel_number:02}/gate/release"), OscValue::Float(gate.release))); } }
            if !process_seen { ui.colored_label(theme().warning, "Valores locales de inicio; conecta la mesa para leer el canal antes de editarlo."); }
        });
        if !keep_open {
            self.gate_open = None;
        }
    }

    fn dynamics_window(&mut self, ctx: &egui::Context) {
        let Some(index) = self.dynamics_open else {
            return;
        };
        let Some(channel) = self.strips.get(index) else {
            self.dynamics_open = None;
            return;
        };
        let channel_number = channel.number;
        let title = format!("DINAMICA - {} - {}", channel.short_label(), channel.name);
        let connected = self.online;
        let commands = self.commands.clone();
        let mut keep_open = true;
        let dyns = &mut self.channel_processing[index].dynamics;
        egui::Window::new(title).open(&mut keep_open).resizable(true).default_width(500.0).show(ctx, |ui| {
            let old_on = dyns.on; ui.checkbox(&mut dyns.on, "Dinámica activada");
            if old_on != dyns.on && connected { let _ = commands.send(Command::Send(format!("/ch/{channel_number:02}/dyn/on"), OscValue::Int(i32::from(dyns.on)))); }
            ui.horizontal(|ui| {
                let old = dyns.mode;
                egui::ComboBox::from_id_salt(("dyn_mode", channel_number)).selected_text(["Compresor", "Expansor"][dyns.mode.clamp(0, 1) as usize]).show_ui(ui, |ui| { ui.selectable_value(&mut dyns.mode, 0, "Compresor"); ui.selectable_value(&mut dyns.mode, 1, "Expansor"); });
                if old != dyns.mode && connected { let _ = commands.send(Command::Send(format!("/ch/{channel_number:02}/dyn/mode"), OscValue::Int(dyns.mode))); }
                let old = dyns.detector;
                egui::ComboBox::from_id_salt(("dyn_detector", channel_number)).selected_text(["Peak", "RMS"][dyns.detector.clamp(0, 1) as usize]).show_ui(ui, |ui| { ui.selectable_value(&mut dyns.detector, 0, "Peak"); ui.selectable_value(&mut dyns.detector, 1, "RMS"); });
                if old != dyns.detector && connected { let _ = commands.send(Command::Send(format!("/ch/{channel_number:02}/dyn/det"), OscValue::Int(dyns.detector))); }
            });

            let mut threshold = linear_from_raw(dyns.threshold, -60.0, 0.0); let old = threshold;
            ui.add(egui::Slider::new(&mut threshold, -60.0..=0.0).step_by(0.5).suffix(" dB").text("Umbral"));
            if (threshold - old).abs() > 0.001 { dyns.threshold = linear_to_raw(threshold, -60.0, 0.0); if connected { let _ = commands.send(Command::Send(format!("/ch/{channel_number:02}/dyn/thr"), OscValue::Float(dyns.threshold))); } }

            const RATIOS: [&str; 12] = ["1.1:1", "1.3:1", "1.5:1", "2:1", "2.5:1", "3:1", "4:1", "5:1", "7:1", "10:1", "20:1", "100:1"];
            let old = dyns.ratio;
            egui::ComboBox::from_id_salt(("dyn_ratio", channel_number)).selected_text(format!("Ratio {}", RATIOS[dyns.ratio.clamp(0, 11) as usize])).show_ui(ui, |ui| { for (index, label) in RATIOS.iter().enumerate() { ui.selectable_value(&mut dyns.ratio, index as i32, *label); } });
            if old != dyns.ratio && connected { let _ = commands.send(Command::Send(format!("/ch/{channel_number:02}/dyn/ratio"), OscValue::Int(dyns.ratio))); }

            let mut knee = linear_from_raw(dyns.knee, 0.0, 5.0); let old = knee;
            ui.add(egui::Slider::new(&mut knee, 0.0..=5.0).suffix(" dB").text("Knee"));
            if (knee - old).abs() > 0.001 { dyns.knee = linear_to_raw(knee, 0.0, 5.0); if connected { let _ = commands.send(Command::Send(format!("/ch/{channel_number:02}/dyn/knee"), OscValue::Float(dyns.knee))); } }

            let mut makeup = linear_from_raw(dyns.makeup, 0.0, 24.0); let old = makeup;
            ui.add(egui::Slider::new(&mut makeup, 0.0..=24.0).step_by(0.5).suffix(" dB").text("Make-up"));
            if (makeup - old).abs() > 0.001 { dyns.makeup = linear_to_raw(makeup, 0.0, 24.0); if connected { let _ = commands.send(Command::Send(format!("/ch/{channel_number:02}/dyn/mgain"), OscValue::Float(dyns.makeup))); } }

            let mut attack = linear_from_raw(dyns.attack, 0.0, 120.0); let old = attack;
            ui.add(egui::Slider::new(&mut attack, 0.0..=120.0).suffix(" ms").text("Ataque"));
            if (attack - old).abs() > 0.001 { dyns.attack = linear_to_raw(attack, 0.0, 120.0); if connected { let _ = commands.send(Command::Send(format!("/ch/{channel_number:02}/dyn/attack"), OscValue::Float(dyns.attack))); } }

            let mut hold = logarithmic_from_raw(dyns.hold, 0.02, 2_000.0); let old = hold;
            ui.add(egui::Slider::new(&mut hold, 0.02..=2_000.0).logarithmic(true).suffix(" ms").text("Hold"));
            if (hold - old).abs() > 0.001 { dyns.hold = logarithmic_to_raw(hold, 0.02, 2_000.0); if connected { let _ = commands.send(Command::Send(format!("/ch/{channel_number:02}/dyn/hold"), OscValue::Float(dyns.hold))); } }

            let mut release = logarithmic_from_raw(dyns.release, 5.0, 4_000.0); let old = release;
            ui.add(egui::Slider::new(&mut release, 5.0..=4_000.0).logarithmic(true).suffix(" ms").text("Release"));
            if (release - old).abs() > 0.001 { dyns.release = logarithmic_to_raw(release, 5.0, 4_000.0); if connected { let _ = commands.send(Command::Send(format!("/ch/{channel_number:02}/dyn/release"), OscValue::Float(dyns.release))); } }

            let mut mix = linear_from_raw(dyns.mix, 0.0, 100.0); let old = mix;
            ui.add(egui::Slider::new(&mut mix, 0.0..=100.0).suffix(" %").text("Mezcla paralela"));
            if (mix - old).abs() > 0.001 { dyns.mix = linear_to_raw(mix, 0.0, 100.0); if connected { let _ = commands.send(Command::Send(format!("/ch/{channel_number:02}/dyn/mix"), OscValue::Float(dyns.mix))); } }
            ui.label("La compresión y el make-up afectan al nivel. Compara con el mismo volumen percibido.");
        });
        if !keep_open {
            self.dynamics_open = None;
        }
    }

    fn eq_window(&mut self, ctx: &egui::Context) {
        let Some(channel_index) = self.eq_open else { return; };
        let Some(channel) = self.strips.get(channel_index) else {
            self.eq_open = None;
            return;
        };
        let title = format!("EQ · {} · {}", channel.short_label(), channel.name);
        let channel_number = channel.number;
        let connected = self.online;
        let commands = self.commands.clone();
        let presets = self.eq_presets.clone();
        let channel_presets = self.channel_presets.clone();
        let mut selected_preset = self.selected_eq_preset.min(presets.len().saturating_sub(1));
        let mut selected_band = self.selected_eq_band.min(3);
        let mut keep_open = true;
        let eq = &mut self.channel_eq[channel_index];
        let processing = &mut self.channel_processing[channel_index];

        egui::Window::new(title)
            .open(&mut keep_open)
            .resizable(true)
            .default_size([900.0, 720.0])
            .min_width(560.0)
            .show(ctx, |ui| {
                ui.horizontal_wrapped(|ui| {
                    let status = if eq.seen {
                        "Sincronizado con la mesa"
                    } else if connected {
                        "Esperando lectura de la mesa"
                    } else {
                        "Edición local · pendiente de sincronizar"
                    };
                    ui.label(RichText::new(status).size(text_size(14.0)).color(if eq.seen { theme().accent_text } else { theme().warning }));
                    if ui.add_enabled(connected, egui::Button::new("Leer de la mesa")).clicked() {
                        let _ = commands.send(Command::RequestEq(channel_number));
                    }
                });

                glass_frame(12, theme().surface).show(ui, |ui| {
                    ui.label(RichText::new("PRESET DE EQ").strong().color(theme().accent_text));
                    ui.horizontal_wrapped(|ui| {
                        egui::ComboBox::from_id_salt("channel_eq_preset")
                            .width(260.0)
                            .selected_text(presets.get(selected_preset).map(|preset| preset.name.as_str()).unwrap_or("Plano"))
                            .show_ui(ui, |ui| {
                                for (index, preset) in presets.iter().enumerate() {
                                    ui.selectable_value(&mut selected_preset, index, &preset.name);
                                }
                            });
                        self.selected_eq_preset = selected_preset;
                        if ui.add(egui::Button::new("Aplicar preset").fill(theme().accent).corner_radius(7)).clicked() {
                            if let Some(preset) = presets.get(selected_preset) {
                                *eq = preset.state.clone();
                                if connected {
                                    for (path, value) in channel_eq_messages(channel_number, eq) {
                                        let _ = commands.send(Command::Send(path, value));
                                    }
                                }
                            }
                        }
                    });
                    ui.label(RichText::new("Voz, coros, bombo, caja, bajo, guitarras, piano y más. Son puntos de partida: escucha y ajusta cada fuente.").size(text_size(14.0)).color(theme().text_secondary));
                    ui.horizontal_wrapped(|ui| {
                        ui.add(egui::TextEdit::singleline(&mut self.new_eq_preset_name).hint_text("Nombre para guardar este EQ").desired_width(240.0));
                        if ui.add_enabled(!self.new_eq_preset_name.trim().is_empty(), egui::Button::new("Guardar EQ como preset")).clicked() {
                            let name = self.new_eq_preset_name.trim().to_owned();
                            if !name.is_empty() {
                                self.eq_presets.push(EqPreset { name, built_in: false, state: eq.clone() });
                                self.selected_eq_preset = self.eq_presets.len() - 1;
                                save_custom_eq_presets(&self.eq_presets);
                                self.new_eq_preset_name.clear();
                            }
                        }
                    });
                });

                ui.add_space(6.0);
                ui.horizontal_wrapped(|ui| {
                    let old_eq_on = eq.eq_on;
                    ui.checkbox(&mut eq.eq_on, "EQ activado");
                    if old_eq_on != eq.eq_on && connected {
                        let _ = commands.send(Command::Send(format!("/ch/{channel_number:02}/eq/on"), OscValue::Int(i32::from(eq.eq_on))));
                    }
                    ui.separator();
                    let old_hpf_on = eq.hpf_on;
                    ui.checkbox(&mut eq.hpf_on, "Filtro pasa altos");
                    if old_hpf_on != eq.hpf_on && connected {
                        let _ = commands.send(Command::Send(format!("/ch/{channel_number:02}/preamp/hpon"), OscValue::Int(i32::from(eq.hpf_on))));
                    }
                    let mut hpf_hz = eq_frequency_from_raw(eq.hpf, 20.0, 400.0);
                    if ui.add_enabled(eq.hpf_on, egui::Slider::new(&mut hpf_hz, 20.0..=400.0).logarithmic(true).suffix(" Hz").text("Corte")).changed() {
                        eq.hpf = eq_frequency_to_raw(hpf_hz, 20.0, 400.0);
                        if connected { let _ = commands.send(Command::Send(format!("/ch/{channel_number:02}/preamp/hpf"), OscValue::Float(eq.hpf))); }
                    }
                });

                ui.label(RichText::new("CURVA ESTIMADA · arrastra los puntos para ajustar").size(text_size(13.0)).strong().color(theme().accent_text));
                let hpf_frequency = eq.hpf_on.then(|| eq_frequency_from_raw(eq.hpf, 20.0, 400.0));
                let (graph_edit, selected) = draw_eq_graph(ui, &eq.bands, hpf_frequency, selected_band, eq.eq_on);
                if let Some(selected) = selected { selected_band = selected; }
                match graph_edit {
                    Some(EqGraphEdit::Band { index, frequency, gain }) => {
                        if let Some(band) = eq.bands.get_mut(index) {
                            band.frequency = eq_frequency_to_raw(frequency, 20.0, 20_000.0);
                            band.gain = eq_gain_to_raw(gain);
                            selected_band = index;
                            if connected {
                                let _ = commands.send(Command::Send(format!("/ch/{channel_number:02}/eq/{}/f", index + 1), OscValue::Float(band.frequency)));
                                let _ = commands.send(Command::Send(format!("/ch/{channel_number:02}/eq/{}/g", index + 1), OscValue::Float(band.gain)));
                            }
                        }
                    }
                    Some(EqGraphEdit::Hpf { frequency }) => {
                        eq.hpf = eq_frequency_to_raw(frequency, 20.0, 400.0);
                        if connected { let _ = commands.send(Command::Send(format!("/ch/{channel_number:02}/preamp/hpf"), OscValue::Float(eq.hpf))); }
                    }
                    None => {}
                }

                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new("BANDAS").strong().color(theme().accent_text));
                    for band_index in 0..eq.bands.len() {
                        if ui.selectable_label(selected_band == band_index, format!("Banda {}", band_index + 1)).clicked() {
                            selected_band = band_index;
                        }
                    }
                });
                let band = &mut eq.bands[selected_band];
                glass_frame(12, theme().surface).show(ui, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.heading(format!("Banda {}", selected_band + 1));
                        let old_on = band.on;
                        ui.checkbox(&mut band.on, "Activa");
                        if old_on != band.on && connected {
                            let _ = commands.send(Command::Send(format!("/ch/{channel_number:02}/eq/{}/on", selected_band + 1), OscValue::Int(i32::from(band.on))));
                        }
                        let old_kind = band.kind;
                        egui::ComboBox::from_id_salt(("eq_band_type", channel_number, selected_band))
                            .selected_text(eq_band_type_name(band.kind))
                            .show_ui(ui, |ui| {
                                for kind in 0..=5 { ui.selectable_value(&mut band.kind, kind, eq_band_type_name(kind)); }
                            });
                        if old_kind != band.kind && connected {
                            let _ = commands.send(Command::Send(format!("/ch/{channel_number:02}/eq/{}/type", selected_band + 1), OscValue::Int(band.kind)));
                        }
                    });
                    ui.add_enabled_ui(band.on, |ui| {
                        ui.columns(2, |columns| {
                            let mut frequency = eq_frequency_from_raw(band.frequency, 20.0, 20_000.0);
                            if columns[0].add(egui::Slider::new(&mut frequency, 20.0..=20_000.0).logarithmic(true).suffix(" Hz").text("Frecuencia")).changed() {
                                band.frequency = eq_frequency_to_raw(frequency, 20.0, 20_000.0);
                                if connected { let _ = commands.send(Command::Send(format!("/ch/{channel_number:02}/eq/{}/f", selected_band + 1), OscValue::Float(band.frequency))); }
                            }
                            let mut gain = eq_gain_from_raw(band.gain);
                            if columns[1].add(egui::Slider::new(&mut gain, -15.0..=15.0).step_by(0.25).suffix(" dB").text("Ganancia")).changed() {
                                band.gain = eq_gain_to_raw(gain);
                                if connected { let _ = commands.send(Command::Send(format!("/ch/{channel_number:02}/eq/{}/g", selected_band + 1), OscValue::Float(band.gain))); }
                            }
                        });
                        let mut q = eq_q_from_raw(band.q);
                        if ui.add(egui::Slider::new(&mut q, 0.3..=10.0).logarithmic(true).suffix(" Q").text("Anchura")).changed() {
                            band.q = eq_q_to_raw(q);
                            if connected { let _ = commands.send(Command::Send(format!("/ch/{channel_number:02}/eq/{}/q", selected_band + 1), OscValue::Float(band.q))); }
                        }
                    });
                });

                ui.collapsing("Presets completos de canal", |ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(RichText::new("EQ + procesado").strong());
                        let mut selected = self.selected_channel_preset.min(channel_presets.len().saturating_sub(1));
                        egui::ComboBox::from_id_salt("full_channel_preset")
                            .width(240.0)
                            .selected_text(channel_presets.get(selected).map(|preset| preset.name.as_str()).unwrap_or("Sin presets guardados"))
                            .show_ui(ui, |ui| {
                                for (index, preset) in channel_presets.iter().enumerate() {
                                    ui.selectable_value(&mut selected, index, &preset.name);
                                }
                            });
                        self.selected_channel_preset = selected;
                        if ui.add_enabled(!channel_presets.is_empty(), egui::Button::new("Aplicar al canal").fill(theme().accent).corner_radius(7)).clicked() {
                            if let Some(preset) = channel_presets.get(selected) {
                                *eq = preset.eq.clone();
                                *processing = preset.processing;
                                if connected {
                                    for (path, value) in channel_eq_messages(channel_number, eq).into_iter().chain(channel_processing_messages(channel_number, processing)) {
                                        let _ = commands.send(Command::Send(path, value));
                                    }
                                }
                            }
                        }
                    });
                    ui.horizontal_wrapped(|ui| {
                        ui.add(egui::TextEdit::singleline(&mut self.new_channel_preset_name).hint_text("Nombre para guardar el canal").desired_width(255.0));
                        if ui.add_enabled(!self.new_channel_preset_name.trim().is_empty(), egui::Button::new("Guardar canal completo")).clicked() {
                            let name = self.new_channel_preset_name.trim().to_owned();
                            if !name.is_empty() {
                                self.channel_presets.push(ChannelPreset { name, eq: eq.clone(), processing: *processing });
                                self.selected_channel_preset = self.channel_presets.len() - 1;
                                save_channel_presets(&self.channel_presets);
                                self.new_channel_preset_name.clear();
                            }
                        }
                    });
                    ui.label("Incluye EQ, filtro pasa altos, trim, polaridad, panorama, gate, dinamica y grupos; no incluye fuente, envios ni fader.");
                });
            });

        if !keep_open { self.eq_open = None; }
        self.selected_eq_band = selected_band;
        self.selected_eq_preset = selected_preset;
    }
}

fn fader_db(value: f32) -> Option<f32> {
    if value <= 0.0 {
        None
    } else if value < 0.0625 {
        Some(value * 480.0 - 90.0)
    } else if value < 0.25 {
        Some(value * 160.0 - 70.0)
    } else if value < 0.5 {
        Some(value * 80.0 - 50.0)
    } else {
        Some(value * 40.0 - 30.0)
    }
}

fn meter_db(value: f32) -> Option<f32> {
    if value <= 0.0 {
        None
    } else {
        Some(20.0 * value.log10())
    }
}

fn meter_fraction(value: f32) -> f32 {
    meter_db(value)
        .map(|db| ((db + 60.0) / 60.0).clamp(0.0, 1.0))
        .unwrap_or(0.0)
}

fn glass_frame(radius: u8, fill: Color32) -> Frame {
    Frame::new()
        .fill(fill)
        .stroke(Stroke::new(1.0, theme().outline))
        .corner_radius(CornerRadius::same(radius))
        .inner_margin(egui::Margin::same(12))
        .shadow(egui::Shadow {
            offset: [0, 5],
            blur: 14,
            spread: 0,
            color: Color32::from_black_alpha(18),
        })
}

fn liquid_glass_frame(radius: u8) -> Frame {
    Frame::new()
        .fill(theme().surface)
        .stroke(Stroke::new(
            1.0,
            theme().outline,
        ))
        .corner_radius(CornerRadius::same(radius))
        .inner_margin(egui::Margin::same(12))
        .shadow(egui::Shadow {
            offset: [0, 7],
            blur: 22,
            spread: 0,
            color: Color32::from_rgba_unmultiplied(28, 54, 80, 28),
        })
}

impl eframe::App for X32App {
    fn ui(&mut self, root_ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.process_events();
        ACTIVE_THEME.with(|current| current.set(Theme::new(self.settings.dark_theme)));
        TEXT_SCALE.with(|scale| scale.set(self.settings.text_scale));
        let ctx = root_ui.ctx().clone();
        ctx.request_repaint_after(Duration::from_millis(40));
        ctx.set_zoom_factor(self.settings.ui_scale);

        let mut style = (*ctx.style_of(egui::Theme::Light)).clone();
        style.spacing.interact_size = Vec2::new(48.0, 48.0);
        style.text_styles.insert(egui::TextStyle::Body, egui::FontId::proportional(text_size(14.0)));
        style.text_styles.insert(egui::TextStyle::Button, egui::FontId::proportional(text_size(14.0)));
        style.text_styles.insert(egui::TextStyle::Small, egui::FontId::proportional(text_size(12.0)));
        style.text_styles.insert(egui::TextStyle::Heading, egui::FontId::proportional(text_size(18.0)));
        style.text_styles.insert(egui::TextStyle::Monospace, egui::FontId::monospace(text_size(14.0)));
        style.spacing.button_padding = Vec2::new(12.0, 10.0);
        style.spacing.item_spacing = Vec2::new(8.0, 8.0);
        style.spacing.slider_rail_height = 4.0;
        ctx.set_style_of(egui::Theme::Light, style);

        let mut visuals = if self.settings.dark_theme { egui::Visuals::dark() } else { egui::Visuals::light() };
        visuals.panel_fill = theme().canvas;
        visuals.window_fill = theme().surface;
        visuals.extreme_bg_color = theme().surface;
        visuals.faint_bg_color = theme().surface_alt;
        visuals.widgets.noninteractive.bg_fill = theme().surface_alt;
        visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0, theme().text_secondary);
        visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, theme().outline);
        visuals.widgets.inactive.bg_fill = theme().surface;
        visuals.widgets.inactive.fg_stroke = Stroke::new(1.4, theme().text_main);
        visuals.widgets.inactive.bg_stroke = Stroke::new(1.0, theme().outline);
        visuals.widgets.hovered.bg_fill = theme().accent_soft;
        visuals.widgets.hovered.fg_stroke = Stroke::new(1.6, theme().accent_hover);
        visuals.widgets.hovered.bg_stroke = Stroke::new(1.2, theme().accent);
        visuals.widgets.active.bg_fill = theme().accent;
        visuals.widgets.active.fg_stroke = Stroke::new(1.6, Color32::WHITE);
        visuals.widgets.active.bg_stroke = Stroke::new(1.2, theme().accent_hover);
        visuals.widgets.open.bg_fill = theme().accent_soft;
        visuals.widgets.open.fg_stroke = Stroke::new(1.5, theme().accent_hover);
        visuals.selection.bg_fill = theme().accent;
        visuals.override_text_color = Some(theme().text_main);
        visuals.disabled_alpha = 0.78;
        visuals.hyperlink_color = theme().accent;
        ctx.set_visuals(visuals);

        root_ui.painter().rect_filled(
            root_ui.max_rect(),
            CornerRadius::ZERO,
            theme().canvas,
        );

        egui::Panel::top("connection_header")
            .frame(
                Frame::new()
                    .fill(theme().surface)
                    .inner_margin(egui::Margin::symmetric(16, 12))
                    .outer_margin(egui::Margin::symmetric(10, 8))
                    .corner_radius(CornerRadius::same(18))
                    .stroke(Stroke::new(
                        1.0,
                        theme().outline,
                    ))
                    .shadow(egui::Shadow {
                        offset: [0, 5],
                        blur: 20,
                        spread: 0,
                        color: Color32::from_rgba_unmultiplied(28, 54, 80, 24),
                    }),
            )
            .show(root_ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new("X32").size(text_size(25.0)).strong().color(theme().accent_text));
                    ui.vertical(|ui| {
                        ui.label(
                            RichText::new("X32 CONTROL DESK")
                                .size(text_size(14.0))
                                .strong()
                                .color(theme().text_main),
                        );
                        ui.label(
                            RichText::new("MIXER · OSC / ETHERNET")
                                .size(text_size(13.0))
                                .color(theme().text_secondary),
                        );
                    });
                    ui.add_space(12.0);
                    ui.label(
                        RichText::new("IP DE LA MESA")
                            .size(text_size(14.0))
                            .color(theme().text_secondary),
                    );
                    ui.add(
                        egui::TextEdit::singleline(&mut self.host)
                            .desired_width(145.0)
                            .font(egui::TextStyle::Monospace),
                    );
                    ui.label(
                        RichText::new("UDP")
                            .size(text_size(12.0))
                            .color(theme().text_secondary),
                    );
                    ui.add(
                        egui::TextEdit::singleline(&mut self.port)
                            .desired_width(65.0)
                            .font(egui::TextStyle::Monospace),
                    );
                    if !self.online {
                        if ui
                            .add(
                                egui::Button::new(
                                    RichText::new("Conectar").strong().color(Color32::WHITE),
                                )
                                .fill(theme().accent)
                                .corner_radius(8)
                                .min_size(Vec2::new(112.0, 42.0)),
                            )
                            .clicked()
                        {
                            self.connect();
                        }
                    } else if ui
                        .add(
                            egui::Button::new(RichText::new("Desconectar").size(text_size(13.0)).strong())
                                .corner_radius(8)
                                .min_size(Vec2::new(125.0, 42.0)),
                        )
                        .clicked()
                    {
                        let _ = self.commands.send(Command::Disconnect);
                    }
                    let status_color = if self.online {
                        theme().accent
                    } else {
                        theme().warning
                    };
                    ui.add_space(8.0);
                    ui.painter().circle_filled(
                        ui.cursor().left_top() + Vec2::new(0.0, 8.0),
                        5.0,
                        status_color,
                    );
                    ui.label(RichText::new(&self.status).size(text_size(14.0)).color(status_color));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui.add_sized([128.0, 44.0], egui::Button::new(RichText::new("Apariencia").size(text_size(14.0)).strong().color(Color32::WHITE)).fill(theme().accent).corner_radius(8)).clicked() {
                            self.settings_open = !self.settings_open;
                        }
                        ui.label(
                            RichText::new("X32 RACK · FW 4.x")
                                .size(text_size(13.0))
                                .color(theme().text_secondary),
                        );
                    });
                });
            });

        egui::CentralPanel::default().frame(Frame::new().fill(theme().canvas).inner_margin(egui::Margin::symmetric(16, 16))).show(root_ui, |ui| {
            let canvas = ui.max_rect();
            let painter = ui.painter();
            painter.circle_filled(
                egui::pos2(canvas.right() - 130.0, canvas.top() + 120.0),
                300.0,
                Color32::from_rgba_unmultiplied(100, 177, 229, 24),
            );
            painter.circle_filled(
                egui::pos2(canvas.left() + 120.0, canvas.bottom() - 70.0),
                260.0,
                Color32::from_rgba_unmultiplied(115, 151, 221, 18),
            );
            painter.circle_stroke(
                egui::pos2(canvas.right() - 170.0, canvas.top() + 150.0),
                380.0,
                Stroke::new(1.0, Color32::from_rgba_unmultiplied(255, 255, 255, 85)),
            );
            // Use the visible, DPI-scaled egui clip rectangle, not the layout's
            // potentially unbounded available height inside a scroll area.
            let visible_height = (ui.clip_rect().bottom() - ui.cursor().top()).max(0.0);
            let header_height = (visible_height - 400.0).max(40.0).min(visible_height);
            egui::ScrollArea::vertical().id_salt("mixer_header_scroll").max_height(header_height).auto_shrink([false, true]).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.label(RichText::new("MEZCLA EN DIRECTO").size(text_size(13.0)).strong().color(theme().accent_text));
                    ui.heading(RichText::new(self.layer.label()).size(text_size(27.0)).strong().color(theme().text_main));
                });
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let received = self.strips.iter().filter(|strip| strip.seen).count();
                    let meters = self.strips.iter().filter(|strip| strip.meter_seen).count();
                    ui.label(RichText::new(format!("Datos recibidos: {received}/{} controles · {meters} medidores", self.strips.len())).size(text_size(14.0)).color(theme().text_secondary));
                });
            });
            ui.label(RichText::new(self.layer.description()).size(text_size(13.0)).color(theme().text_secondary));
            ui.add_space(10.0);
            egui::ScrollArea::horizontal()
            .id_salt("layer_tabs_scroll")
            .max_height(82.0)
            .auto_shrink([false, true])
            .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.label(RichText::new("MEZCLA").size(text_size(14.0)).strong().color(theme().text_secondary));
                    ui.horizontal(|ui| {
                        for layer in [Layer::Inputs, Layer::AuxIn, Layer::FxReturns, Layer::FxRack, Layer::Buses, Layer::Dca, Layer::MainMatrix] {
                            let selected = self.layer == layer;
                            let fill = if selected { theme().accent } else { theme().surface };
                            let text_color = if selected { Color32::WHITE } else { theme().text_secondary };
                            let label = layer.label();
                            let width = if label.len() > 10 { 148.0 } else { 118.0 };
                            if ui.add_sized([width, 48.0], egui::Button::new(RichText::new(label).size(text_size(13.0)).strong().color(text_color)).fill(fill).stroke(Stroke::new(1.0, Color32::from_rgba_unmultiplied(255, 255, 255, 235))).corner_radius(14)).clicked() {
                                self.layer = layer;
                            }
                        }
                    });
                });
                ui.separator();
                ui.vertical(|ui| {
                    ui.label(RichText::new("SALIDAS").size(text_size(14.0)).strong().color(theme().text_secondary));
                    ui.horizontal(|ui| {
                        for layer in [Layer::Ultranet, Layer::XlrOut, Layer::AuxOut] {
                            let selected = self.layer == layer;
                            let fill = if selected { theme().accent } else { theme().surface };
                            let text_color = if selected { Color32::WHITE } else { theme().text_secondary };
                            if ui.add_sized([118.0, 48.0], egui::Button::new(RichText::new(layer.label()).size(text_size(13.0)).strong().color(text_color)).fill(fill).stroke(Stroke::new(1.0, Color32::from_rgba_unmultiplied(255, 255, 255, 235))).corner_radius(14)).clicked() {
                                self.layer = layer;
                            }
                        }
                    });
                });
            });
            });
            ui.add_space(12.0);

            if matches!(self.layer, Layer::Inputs | Layer::Buses) {
            liquid_glass_frame(16).show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new("Atajos de canal").strong().color(theme().accent_text));
                    egui::ComboBox::from_id_salt("processing_channel")
                        .selected_text(format!("{} · {}", self.strips[self.selected_processing_channel].short_label(), self.strips[self.selected_processing_channel].name))
                        .show_ui(ui, |ui| {
                            for (index, channel) in self.strips.iter().take(CHANNELS).enumerate() {
                                ui.selectable_value(&mut self.selected_processing_channel, index, format!("{} · {}", channel.short_label(), channel.name));
                            }
                        });
                    let target = self.selected_processing_channel;
                    let channel_number = target + 1;
                    if ui.add_sized([100.0, 42.0], egui::Button::new(RichText::new("Canal").strong()).corner_radius(8)).clicked() {
                        self.preamp_open = Some(target); self.gate_open = None; self.dynamics_open = None; self.eq_open = None;
                        let _ = self.commands.send(Command::RequestChannelProcessing(channel_number));
                    }
                    if ui.add_sized([90.0, 42.0], egui::Button::new(RichText::new("Gate").strong()).corner_radius(8)).clicked() {
                        self.gate_open = Some(target); self.preamp_open = None; self.dynamics_open = None; self.eq_open = None;
                        let _ = self.commands.send(Command::RequestChannelProcessing(channel_number));
                    }
                    if ui.add_sized([110.0, 42.0], egui::Button::new(RichText::new("Dinámica").strong()).corner_radius(8)).clicked() {
                        self.dynamics_open = Some(target); self.preamp_open = None; self.gate_open = None; self.eq_open = None;
                        let _ = self.commands.send(Command::RequestChannelProcessing(channel_number));
                    }
                    if ui.add_sized([120.0, 42.0], egui::Button::new(RichText::new("EQ y presets").strong().color(Color32::WHITE)).fill(theme().accent).corner_radius(8)).clicked() {
                        self.eq_open = Some(target); self.preamp_open = None; self.gate_open = None; self.dynamics_open = None;
                        let _ = self.commands.send(Command::RequestEq(channel_number));
                        let _ = self.commands.send(Command::RequestChannelProcessing(channel_number));
                    }
                });
            });
            ui.add_space(12.0);
            }

            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new("Grupos de mute").strong().color(theme().accent_text));
                for group in 1..=6 {
                    if ui.add_enabled(self.online, egui::Button::new(RichText::new(format!("MG {group}")).color(if self.mute_groups[group - 1] { Color32::WHITE } else { theme().text_main })).fill(if self.mute_groups[group - 1] { theme().meter_clip } else { theme().surface_alt })).on_hover_text(format!("Alternar el grupo de mute {group}")).clicked() {
                        self.mute_groups[group - 1] = !self.mute_groups[group - 1];
                        let _ = self.commands.send(Command::Send(format!("/config/mute/{group}"), OscValue::Int(i32::from(self.mute_groups[group - 1]))));
                    }
                }
            });
            ui.add_space(10.0);

            if self.settings_open {
                liquid_glass_frame(16).show(ui, |ui| {
                    ui.label(RichText::new("Ajustes de interfaz").size(text_size(14.0)).strong().color(theme().accent_text));
                    let before = self.settings;
                    ui.label("Ajusta los controles a tu pantalla. Los cambios se guardan automáticamente.");
                    ui.horizontal(|ui| {
                        ui.label("Tema");
                        ui.selectable_value(&mut self.settings.dark_theme, true, "Oscuro");
                        ui.selectable_value(&mut self.settings.dark_theme, false, "Claro");
                    });
                    ui.horizontal_wrapped(|ui| {
                        ui.add(egui::Slider::new(&mut self.settings.ui_scale, 0.8..=1.5).step_by(0.05).text("Escala de interfaz").suffix("×"));
                        ui.add(egui::Slider::new(&mut self.settings.text_scale, 0.85..=1.5).step_by(0.05).text("Tamaño de texto").suffix("×"));
                        ui.add(egui::Slider::new(&mut self.settings.button_height, 40.0..=72.0).text("Botones (alto)").suffix(" px"));
                        ui.add(egui::Slider::new(&mut self.settings.fader_width, 16.0..=48.0).text("Fader (ancho)").suffix(" px"));
                        ui.add(egui::Slider::new(&mut self.settings.fader_knob_diameter, 20.0..=64.0).text("Pomo del fader").suffix(" px"))
                            .on_hover_text("Ajusta el diámetro del pomo; la pista gana el ancho necesario automáticamente.");
                        ui.add(egui::Slider::new(&mut self.settings.fader_height, 150.0..=360.0).text("Fader (alto)").suffix(" px"));
                        ui.add(egui::Slider::new(&mut self.settings.channel_width, 60.0..=120.0).text("Pista (ancho)").suffix(" px"));
                    });
                    if (before.ui_scale - self.settings.ui_scale).abs() > 0.01
                        || before.dark_theme != self.settings.dark_theme
                        || (before.text_scale - self.settings.text_scale).abs() > 0.01
                        || (before.button_height - self.settings.button_height).abs() > 0.1
                        || (before.fader_width - self.settings.fader_width).abs() > 0.1
                        || (before.fader_knob_diameter - self.settings.fader_knob_diameter).abs() > 0.1
                        || (before.fader_height - self.settings.fader_height).abs() > 0.1
                        || (before.channel_width - self.settings.channel_width).abs() > 0.1
                    {
                        save_ui_settings(self.settings);
                    }
                    if ui.button("Restablecer tamaños de interfaz").clicked() {
                        self.settings = UiSettings::default();
                        save_ui_settings(self.settings);
                    }
                });
                ui.add_space(10.0);
            }

            if self.layer == Layer::Buses {
                ui.horizontal_wrapped(|ui| {
                    let selected_fill = if self.sends_on_fader { theme().surface } else { theme().accent };
                    if ui.add_sized([160.0, 44.0], egui::Button::new("MASTERS DE BUS").fill(selected_fill).corner_radius(8)).clicked() {
                        self.sends_on_fader = false;
                    }
                    let send_fill = if self.sends_on_fader { theme().accent } else { theme().surface };
                    if ui.add_sized([180.0, 44.0], egui::Button::new("ENVÍOS / IEM").fill(send_fill).corner_radius(8)).clicked() {
                        self.sends_on_fader = true;
                        for strip in &mut self.send_strips { strip.send_target = Some(self.send_bus); }
                        let _ = self.commands.send(Command::RequestBusSends(self.send_bus));
                    }
                    if self.sends_on_fader {
                        let old_bus = self.send_bus;
                        egui::ComboBox::from_id_salt("bus_send_target")
                            .selected_text(format!("Bus {:02}", self.send_bus))
                            .show_ui(ui, |ui| {
                                for bus in 1..=BUSES {
                                    ui.selectable_value(&mut self.send_bus, bus, format!("Bus {bus:02}"));
                                }
                            });
                        if old_bus != self.send_bus {
                            for strip in &mut self.send_strips { strip.send_target = Some(self.send_bus); }
                            let _ = self.commands.send(Command::RequestBusSends(self.send_bus));
                        }
                    }
                });
                ui.add_space(10.0);
            }
            liquid_glass_frame(16).show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new("VISTA DE DIRECTO").size(text_size(14.0)).strong().color(theme().accent_text));
                    ui.label(RichText::new("Controles grandes, contraste claro y canales ajustados al ancho disponible.").size(text_size(14.0)).color(theme().text_secondary));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.label(RichText::new("RUST  ·  EGUI  ·  OSC/UDP").size(text_size(13.0)).monospace().color(theme().text_secondary));
                    });
                });
            });
            });

            if self.layer == Layer::FxRack {
                egui::ScrollArea::vertical().show(ui, |ui| self.fx_rack_ui(ui));
            } else if matches!(self.layer, Layer::Ultranet | Layer::XlrOut | Layer::AuxOut) {
                egui::ScrollArea::vertical().show(ui, |ui| self.output_routes_ui(ui));
            } else {
                let send_mode = self.layer == Layer::Buses && self.sends_on_fader;
                let range = if send_mode { 0..CHANNELS } else { self.layer.range() };
                // Reserve the horizontal scrollbar and spacing at the bottom.
                let strip_height = (ui.clip_rect().bottom() - ui.cursor().top() - 20.0).max(0.0);
                egui::ScrollArea::horizontal().auto_shrink([false, false]).show(ui, |ui| {
                    ui.horizontal_top(|ui| {
                        ui.spacing_mut().item_spacing.x = 4.0;
                        for index in range {
                            self.channel_strip(ui, index, send_mode, strip_height);
                        }
                    });
                });
            }

        });
        self.bus_eq_window(&ctx);
        self.preamp_window(&ctx);
        self.gate_window(&ctx);
        self.dynamics_window(&ctx);
        self.eq_window(&ctx);
        self.rename_window(&ctx);
    }
}

fn main() -> eframe::Result<()> {
    let arguments: Vec<String> = std::env::args().collect();
    if arguments
        .get(1)
        .is_some_and(|argument| argument == "--probe")
    {
        let host = arguments.get(2).map(String::as_str).unwrap_or(DEFAULT_HOST);
        match probe_mixer(host, DEFAULT_PORT) {
            Ok(()) => std::process::exit(0),
            Err(error) => {
                eprintln!("{error}");
                std::process::exit(1);
            }
        }
    }
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("X32 Control Desk")
            .with_inner_size([1280.0, 800.0])
            .with_min_inner_size([720.0, 560.0]),
        ..Default::default()
    };
    eframe::run_native(
        "X32 Control Desk",
        options,
        Box::new(|_creation_context| Ok(Box::new(X32App::new()))),
    )
}
