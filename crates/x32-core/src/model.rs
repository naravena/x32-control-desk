use crate::osc::{linear_to_raw, logarithmic_to_raw};
use std::time::Instant;
pub const CHANNELS: usize = 32;
pub const AUX_INPUTS: usize = 8;
pub const FX_RETURNS: usize = 8;
pub const FX_ENGINES: usize = 4;
pub const BUSES: usize = 16;
pub const DCAS: usize = 8;
pub const MATRICES: usize = 6;
pub const MAIN_OUTPUTS: usize = 2;

#[derive(Clone, Debug)]
pub enum OscValue {
    Int(i32),
    Float(f32),
    String(String),
    Meters(Vec<f32>),
}

#[derive(Debug)]
pub enum Command {
    Connect(String, u16),
    Disconnect,
    Discover,
    RequestBusSends(usize),
    RequestEq(usize),
    RequestChannelProcessing(usize),
    RequestBusEq(usize),
    RequestFx(usize),
    RequestScenes,
    SetFxType(usize, i32),
    SetRtaSubscription(bool),
    Send(String, OscValue),
}

#[derive(Debug)]
pub enum Event {
    Status(String, bool),
    Message(String, OscValue, bool),
    MixerInfo(MixerInfo),
    Discovered(Vec<MixerInfo>),
}

#[derive(Debug, Clone)]
pub struct MixerInfo {
    pub ip: String,
    pub name: String,
    pub model: String,
    pub firmware: String,
}

#[derive(Clone)]
pub struct SceneInfo {
    pub index: usize,
    pub name: String,
    pub notes: String,
}

#[derive(Clone, Copy)]
pub struct MonitorState {
    pub level: f32,
    pub dim: bool,
    pub mono: bool,
    pub mute: bool,
    pub level_seen: bool,
    pub dim_seen: bool,
    pub mono_seen: bool,
    pub mute_seen: bool,
}

impl MonitorState {
    pub fn new() -> Self {
        Self {
            level: 0.0,
            dim: false,
            mono: false,
            mute: true,
            level_seen: false,
            dim_seen: false,
            mono_seen: false,
            mute_seen: false,
        }
    }
}

#[derive(Clone, Copy)]
pub struct TalkbackPathState {
    pub level: f32,
    pub dim: bool,
    pub latch: bool,
    pub level_seen: bool,
    pub dim_seen: bool,
    pub latch_seen: bool,
}

impl TalkbackPathState {
    pub fn new() -> Self {
        Self {
            level: 0.0,
            dim: false,
            latch: false,
            level_seen: false,
            dim_seen: false,
            latch_seen: false,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum StripKind {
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
pub struct EqBand {
    pub on: bool,
    pub kind: i32,
    pub frequency: f32,
    pub gain: f32,
    pub q: f32,
}

impl EqBand {
    pub fn new(index: usize) -> Self {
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
pub struct BusEq {
    pub on: bool,
    pub seen: bool,
    pub bands: [EqBand; 6],
}

#[derive(Clone)]
pub struct FxSlot {
    pub effect_type: i32,
    pub type_seen: bool,
    pub source_left: i32,
    pub source_right: i32,
    pub source_seen: bool,
    pub parameters: [f32; 12],
    pub parameter_int: [bool; 12],
    pub parameters_seen: [bool; 12],
}

impl FxSlot {
    pub fn new() -> Self {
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
pub struct FxFloatSpec {
    pub index: usize,
    pub label: &'static str,
    pub minimum: f32,
    pub maximum: f32,
    pub logarithmic: bool,
}

pub const HALL_REVERB_PARAMS: [FxFloatSpec; 12] = [
    FxFloatSpec {
        index: 0,
        label: "Pre-delay",
        minimum: 0.0,
        maximum: 200.0,
        logarithmic: false,
    },
    FxFloatSpec {
        index: 1,
        label: "Decay",
        minimum: 0.2,
        maximum: 5.0,
        logarithmic: true,
    },
    FxFloatSpec {
        index: 2,
        label: "Tamaño",
        minimum: 2.0,
        maximum: 100.0,
        logarithmic: false,
    },
    FxFloatSpec {
        index: 3,
        label: "Damping",
        minimum: 1_000.0,
        maximum: 20_000.0,
        logarithmic: true,
    },
    FxFloatSpec {
        index: 4,
        label: "Difusión",
        minimum: 1.0,
        maximum: 30.0,
        logarithmic: false,
    },
    FxFloatSpec {
        index: 5,
        label: "Nivel",
        minimum: -12.0,
        maximum: 12.0,
        logarithmic: false,
    },
    FxFloatSpec {
        index: 6,
        label: "Corte grave",
        minimum: 10.0,
        maximum: 500.0,
        logarithmic: true,
    },
    FxFloatSpec {
        index: 7,
        label: "Corte agudo",
        minimum: 200.0,
        maximum: 20_000.0,
        logarithmic: true,
    },
    FxFloatSpec {
        index: 8,
        label: "Bass multiplier",
        minimum: 0.5,
        maximum: 2.0,
        logarithmic: true,
    },
    FxFloatSpec {
        index: 9,
        label: "Anchura",
        minimum: 0.0,
        maximum: 50.0,
        logarithmic: false,
    },
    FxFloatSpec {
        index: 10,
        label: "Shape",
        minimum: 0.0,
        maximum: 250.0,
        logarithmic: false,
    },
    FxFloatSpec {
        index: 11,
        label: "Modulación",
        minimum: 0.0,
        maximum: 100.0,
        logarithmic: false,
    },
];

pub const PLATE_REVERB_PARAMS: [FxFloatSpec; 12] = [
    FxFloatSpec {
        index: 0,
        label: "Pre-delay",
        minimum: 0.0,
        maximum: 200.0,
        logarithmic: false,
    },
    FxFloatSpec {
        index: 1,
        label: "Decay",
        minimum: 0.5,
        maximum: 10.0,
        logarithmic: true,
    },
    FxFloatSpec {
        index: 2,
        label: "Tamaño",
        minimum: 2.0,
        maximum: 100.0,
        logarithmic: false,
    },
    FxFloatSpec {
        index: 3,
        label: "Damping",
        minimum: 1_000.0,
        maximum: 20_000.0,
        logarithmic: true,
    },
    FxFloatSpec {
        index: 4,
        label: "Difusión",
        minimum: 1.0,
        maximum: 30.0,
        logarithmic: false,
    },
    FxFloatSpec {
        index: 5,
        label: "Nivel",
        minimum: -12.0,
        maximum: 12.0,
        logarithmic: false,
    },
    FxFloatSpec {
        index: 6,
        label: "Corte grave",
        minimum: 10.0,
        maximum: 500.0,
        logarithmic: true,
    },
    FxFloatSpec {
        index: 7,
        label: "Corte agudo",
        minimum: 200.0,
        maximum: 20_000.0,
        logarithmic: true,
    },
    FxFloatSpec {
        index: 8,
        label: "Bass multiplier",
        minimum: 0.5,
        maximum: 2.0,
        logarithmic: true,
    },
    FxFloatSpec {
        index: 9,
        label: "Crossover",
        minimum: 10.0,
        maximum: 500.0,
        logarithmic: true,
    },
    FxFloatSpec {
        index: 10,
        label: "Modulación",
        minimum: 0.0,
        maximum: 50.0,
        logarithmic: false,
    },
    FxFloatSpec {
        index: 11,
        label: "Velocidad de modulación",
        minimum: 0.0,
        maximum: 100.0,
        logarithmic: false,
    },
];

pub const STEREO_CHORUS_PARAMS: [FxFloatSpec; 11] = [
    FxFloatSpec {
        index: 0,
        label: "Velocidad",
        minimum: 0.05,
        maximum: 5.0,
        logarithmic: true,
    },
    FxFloatSpec {
        index: 1,
        label: "Profundidad L",
        minimum: 0.0,
        maximum: 100.0,
        logarithmic: false,
    },
    FxFloatSpec {
        index: 2,
        label: "Profundidad R",
        minimum: 0.0,
        maximum: 100.0,
        logarithmic: false,
    },
    FxFloatSpec {
        index: 3,
        label: "Delay L",
        minimum: 0.5,
        maximum: 50.0,
        logarithmic: true,
    },
    FxFloatSpec {
        index: 4,
        label: "Delay R",
        minimum: 0.5,
        maximum: 50.0,
        logarithmic: true,
    },
    FxFloatSpec {
        index: 5,
        label: "Mezcla",
        minimum: 0.0,
        maximum: 100.0,
        logarithmic: false,
    },
    FxFloatSpec {
        index: 6,
        label: "Corte grave",
        minimum: 10.0,
        maximum: 500.0,
        logarithmic: true,
    },
    FxFloatSpec {
        index: 7,
        label: "Corte agudo",
        minimum: 200.0,
        maximum: 20_000.0,
        logarithmic: true,
    },
    FxFloatSpec {
        index: 8,
        label: "Fase",
        minimum: 0.0,
        maximum: 180.0,
        logarithmic: false,
    },
    FxFloatSpec {
        index: 9,
        label: "Onda",
        minimum: 0.0,
        maximum: 100.0,
        logarithmic: false,
    },
    FxFloatSpec {
        index: 10,
        label: "Anchura",
        minimum: 0.0,
        maximum: 100.0,
        logarithmic: false,
    },
];

pub const STEREO_DELAY_PARAMS: [FxFloatSpec; 9] = [
    FxFloatSpec {
        index: 0,
        label: "Mezcla",
        minimum: 0.0,
        maximum: 100.0,
        logarithmic: false,
    },
    FxFloatSpec {
        index: 1,
        label: "Tiempo",
        minimum: 1.0,
        maximum: 3_000.0,
        logarithmic: false,
    },
    FxFloatSpec {
        index: 5,
        label: "Offset L/R",
        minimum: -100.0,
        maximum: 100.0,
        logarithmic: false,
    },
    FxFloatSpec {
        index: 6,
        label: "Corte grave",
        minimum: 10.0,
        maximum: 500.0,
        logarithmic: true,
    },
    FxFloatSpec {
        index: 7,
        label: "Corte agudo",
        minimum: 200.0,
        maximum: 20_000.0,
        logarithmic: true,
    },
    FxFloatSpec {
        index: 8,
        label: "Corte grave feedback",
        minimum: 10.0,
        maximum: 500.0,
        logarithmic: true,
    },
    FxFloatSpec {
        index: 9,
        label: "Feedback izquierdo",
        minimum: 0.0,
        maximum: 100.0,
        logarithmic: false,
    },
    FxFloatSpec {
        index: 10,
        label: "Feedback derecho",
        minimum: 0.0,
        maximum: 100.0,
        logarithmic: false,
    },
    FxFloatSpec {
        index: 11,
        label: "Corte agudo feedback",
        minimum: 200.0,
        maximum: 20_000.0,
        logarithmic: true,
    },
];
pub const DLY_MODES: &[&str] = &["Stereo", "Cross", "Mono"];
pub const DLY_FACTORS: &[&str] = &["1/4", "3/8", "1/2", "2/3", "1", "4/3", "3/2", "2", "3"];

pub fn fx_float_from_raw(raw: f32, spec: FxFloatSpec) -> f32 {
    if spec.logarithmic {
        spec.minimum * (spec.maximum / spec.minimum).powf(raw.clamp(0.0, 1.0))
    } else {
        spec.minimum + raw.clamp(0.0, 1.0) * (spec.maximum - spec.minimum)
    }
}

pub fn fx_float_to_raw(value: f32, spec: FxFloatSpec) -> f32 {
    if spec.logarithmic {
        (value.clamp(spec.minimum, spec.maximum) / spec.minimum).ln()
            / (spec.maximum / spec.minimum).ln()
    } else {
        (value.clamp(spec.minimum, spec.maximum) - spec.minimum) / (spec.maximum - spec.minimum)
    }
}

pub fn fx_type_name(effect_type: i32) -> &'static str {
    match effect_type {
        0 => "Hall Reverb",
        5 => "Plate Reverb",
        10 => "Stereo Delay",
        13 => "Stereo Chorus",
        _ => "Otro algoritmo",
    }
}

pub fn fx_expected_parameters(effect_type: i32) -> usize {
    if effect_type == 13 { 11 } else { 12 }
}

impl BusEq {
    pub fn new() -> Self {
        Self {
            on: true,
            seen: false,
            bands: std::array::from_fn(EqBand::new),
        }
    }
}

#[derive(Clone)]
pub struct ChannelEq {
    pub eq_on: bool,
    pub hpf_on: bool,
    pub hpf: f32,
    pub seen: bool,
    pub bands: [EqBand; 4],
}

impl ChannelEq {
    pub fn new() -> Self {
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
pub struct EqPreset {
    pub name: String,
    pub built_in: bool,
    pub state: ChannelEq,
}

#[derive(Clone)]
pub struct ChannelPreset {
    pub name: String,
    pub eq: ChannelEq,
    pub processing: ChannelProcessing,
    pub channel_name: Option<String>,
    pub channel_color: Option<i32>,
}

#[derive(Clone, Copy)]
pub struct GateState {
    pub on: bool,
    pub mode: i32,
    pub threshold: f32,
    pub range: f32,
    pub attack: f32,
    pub hold: f32,
    pub release: f32,
}

impl GateState {
    pub fn new() -> Self {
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
pub struct DynamicsState {
    pub on: bool,
    pub mode: i32,
    pub detector: i32,
    pub envelope: i32,
    pub threshold: f32,
    pub ratio: i32,
    pub knee: f32,
    pub makeup: f32,
    pub attack: f32,
    pub hold: f32,
    pub release: f32,
    pub mix: f32,
    pub auto: bool,
}

impl DynamicsState {
    pub fn new() -> Self {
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
pub struct ChannelProcessing {
    pub seen: bool,
    pub trim: f32,
    pub invert: bool,
    pub pan: f32,
    pub dca_mask: i32,
    pub mute_mask: i32,
    pub gate: GateState,
    pub dynamics: DynamicsState,
}

impl ChannelProcessing {
    pub fn new() -> Self {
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
pub struct Strip {
    pub kind: StripKind,
    pub number: usize,
    pub name: String,
    pub color: i32,
    pub fader: f32,
    pub on: bool,
    pub solo: bool,
    pub seen: bool,
    pub meter: f32,
    pub meter_peak: f32,
    pub meter_peak_until: Instant,
    pub meter_updated_at: Instant,
    pub clip: bool,
    pub meter_seen: bool,
    pub gate_gr_db: f32,
    pub comp_gr_db: f32,
    pub gr_seen: bool,
    pub send_target: Option<usize>,
}

impl Strip {
    pub fn new(kind: StripKind, number: usize) -> Self {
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
            meter_peak: 0.0,
            meter_peak_until: Instant::now(),
            meter_updated_at: Instant::now(),
            clip: false,
            meter_seen: false,
            gate_gr_db: 0.0,
            comp_gr_db: 0.0,
            gr_seen: false,
            send_target: None,
        }
    }

    pub fn name_path(&self) -> String {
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

    pub fn color_path(&self) -> String {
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

    pub fn short_label(&self) -> String {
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

    pub fn fader_path(&self) -> String {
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

    pub fn on_path(&self) -> String {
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

    pub fn solo_path(&self) -> Option<String> {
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

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Layer {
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
    Monitor,
    Scenes,
    Rta,
}

impl Layer {
    pub fn label(self) -> &'static str {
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
            Self::Monitor => "Monitor",
            Self::Scenes => "Escenas",
            Self::Rta => "RTA",
        }
    }

    pub fn description(self) -> &'static str {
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
            Self::Monitor => "Control de monitor y ajustes de Talkback.",
            Self::Scenes => "Consulta y navega las escenas del show sin cargarlas.",
            Self::Rta => "Analizador de espectro de 100 bandas de la fuente elegida.",
        }
    }

    pub fn range(self) -> std::ops::Range<usize> {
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
            Self::FxRack
            | Self::Ultranet
            | Self::XlrOut
            | Self::AuxOut
            | Self::Monitor
            | Self::Scenes
            | Self::Rta => 0..0,
        }
    }
}

pub fn fx_source_name(source: i32) -> String {
    match source {
        0 => "Insert".into(),
        1..=16 => format!("Mix Bus {:02}", source),
        17 => "Main C / Mono".into(),
        _ => "Desconocido".into(),
    }
}

pub fn fx_enum_selected(slot: &FxSlot, index: usize, options: &[&str]) -> usize {
    if options.is_empty() {
        return 0;
    }
    let value = slot.parameters[index];
    let selected = if slot.parameter_int[index] || value > 1.0 {
        value.round() as usize
    } else {
        (value.clamp(0.0, 1.0) * (options.len() - 1) as f32).round() as usize
    };
    selected.min(options.len() - 1)
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum OutputKind {
    Xlr,
    Aux,
    Ultranet,
}

#[derive(Clone)]
pub struct OutputRoute {
    pub kind: OutputKind,
    pub number: usize,
    pub source: i32,
    pub tap: i32,
    pub invert: bool,
    pub seen: bool,
}

impl OutputRoute {
    pub fn new(kind: OutputKind, number: usize) -> Self {
        Self {
            kind,
            number,
            source: 0,
            tap: 8,
            invert: false,
            seen: false,
        }
    }
    pub fn source_path(&self) -> String {
        let family = match self.kind {
            OutputKind::Xlr => "main",
            OutputKind::Aux => "aux",
            OutputKind::Ultranet => "p16",
        };
        format!("/outputs/{family}/{:02}/src", self.number)
    }
    pub fn tap_path(&self) -> String {
        let family = match self.kind {
            OutputKind::Xlr => "main",
            OutputKind::Aux => "aux",
            OutputKind::Ultranet => "p16",
        };
        format!("/outputs/{family}/{:02}/pos", self.number)
    }
    pub fn invert_path(&self) -> String {
        let family = match self.kind {
            OutputKind::Xlr => "main",
            OutputKind::Aux => "aux",
            OutputKind::Ultranet => "p16",
        };
        format!("/outputs/{family}/{:02}/invert", self.number)
    }
    pub fn label(&self) -> String {
        match self.kind {
            OutputKind::Xlr => format!("XLR {:02}", self.number),
            OutputKind::Aux => format!("AUX OUT {:02}", self.number),
            OutputKind::Ultranet => format!("P16 {:02}", self.number),
        }
    }
}

pub fn all_routes() -> Vec<OutputRoute> {
    (1..=16)
        .map(|n| OutputRoute::new(OutputKind::Ultranet, n))
        .chain((1..=8).map(|n| OutputRoute::new(OutputKind::Xlr, n)))
        .chain((1..=6).map(|n| OutputRoute::new(OutputKind::Aux, n)))
        .collect()
}

pub fn output_source_name(value: i32) -> String {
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

pub fn output_tap_name(value: i32) -> &'static str {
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

pub fn all_strips() -> Vec<Strip> {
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

impl Default for MonitorState {
    fn default() -> Self {
        Self::new()
    }
}

impl Default for TalkbackPathState {
    fn default() -> Self {
        Self::new()
    }
}

impl Default for FxSlot {
    fn default() -> Self {
        Self::new()
    }
}

impl Default for BusEq {
    fn default() -> Self {
        Self::new()
    }
}

impl Default for ChannelEq {
    fn default() -> Self {
        Self::new()
    }
}

impl Default for GateState {
    fn default() -> Self {
        Self::new()
    }
}

impl Default for DynamicsState {
    fn default() -> Self {
        Self::new()
    }
}

impl Default for ChannelProcessing {
    fn default() -> Self {
        Self::new()
    }
}
