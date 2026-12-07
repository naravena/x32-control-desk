use eframe::egui::{self, Color32};
use std::path::PathBuf;

mod osc;
mod presets;
mod theme;
mod ui;
use osc::{linear_to_raw, logarithmic_to_raw};
use theme::theme;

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

fn main() -> eframe::Result<()> {
    let arguments: Vec<String> = std::env::args().collect();
    if arguments
        .get(1)
        .is_some_and(|argument| argument == "--probe")
    {
        let host = arguments.get(2).map(String::as_str).unwrap_or(DEFAULT_HOST);
        match osc::probe_mixer(host, DEFAULT_PORT) {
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
        Box::new(|_creation_context| Ok(Box::new(ui::X32App::new()))),
    )
}
