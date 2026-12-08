use crate::osc::{linear_to_raw, logarithmic_to_raw};
use std::time::Instant;
pub(crate) const CHANNELS: usize = 32;
pub(crate) const AUX_INPUTS: usize = 8;
pub(crate) const FX_RETURNS: usize = 8;
pub(crate) const FX_ENGINES: usize = 4;
pub(crate) const BUSES: usize = 16;
pub(crate) const DCAS: usize = 8;
pub(crate) const MATRICES: usize = 6;
pub(crate) const MAIN_OUTPUTS: usize = 2;


#[derive(Clone, Debug)]
pub(crate) enum OscValue {
    Int(i32),
    Float(f32),
    String(String),
    Meters(Vec<f32>),
}

#[derive(Debug)]
pub(crate) enum Command {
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
pub(crate) enum Event {
    Status(String, bool),
    Message(String, OscValue, bool),
    MixerInfo(MixerInfo),
    Discovered(Vec<MixerInfo>),
}

#[derive(Debug, Clone)]
pub(crate) struct MixerInfo {
    pub(crate) ip: String,
    pub(crate) name: String,
    pub(crate) model: String,
    pub(crate) firmware: String,
}

#[derive(Clone)]
pub(crate) struct SceneInfo {
    pub(crate) index: usize,
    pub(crate) name: String,
    pub(crate) notes: String,
}

#[derive(Clone, Copy)]
pub(crate) struct MonitorState {
    pub(crate) level: f32,
    pub(crate) dim: bool,
    pub(crate) mono: bool,
    pub(crate) mute: bool,
    pub(crate) level_seen: bool,
    pub(crate) dim_seen: bool,
    pub(crate) mono_seen: bool,
    pub(crate) mute_seen: bool,
}

impl MonitorState {
    pub(crate) fn new() -> Self {
        Self { level: 0.0, dim: false, mono: false, mute: true, level_seen: false, dim_seen: false, mono_seen: false, mute_seen: false }
    }
}

#[derive(Clone, Copy)]
pub(crate) struct TalkbackPathState {
    pub(crate) level: f32,
    pub(crate) dim: bool,
    pub(crate) latch: bool,
    pub(crate) level_seen: bool,
    pub(crate) dim_seen: bool,
    pub(crate) latch_seen: bool,
}

impl TalkbackPathState {
    pub(crate) fn new() -> Self {
        Self { level: 0.0, dim: false, latch: false, level_seen: false, dim_seen: false, latch_seen: false }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum StripKind {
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
pub(crate) struct EqBand {
    pub(crate) on: bool,
    pub(crate) kind: i32,
    pub(crate) frequency: f32,
    pub(crate) gain: f32,
    pub(crate) q: f32,
}

impl EqBand {
    pub(crate) fn new(index: usize) -> Self {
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
pub(crate) struct BusEq {
    pub(crate) on: bool,
    pub(crate) seen: bool,
    pub(crate) bands: [EqBand; 6],
}

#[derive(Clone)]
pub(crate) struct FxSlot {
    pub(crate) effect_type: i32,
    pub(crate) type_seen: bool,
    pub(crate) source_left: i32,
    pub(crate) source_right: i32,
    pub(crate) source_seen: bool,
    pub(crate) parameters: [f32; 12],
    pub(crate) parameter_int: [bool; 12],
    pub(crate) parameters_seen: [bool; 12],
}

impl FxSlot {
    pub(crate) fn new() -> Self {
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
pub(crate) struct FxFloatSpec {
    pub(crate) index: usize,
    pub(crate) label: &'static str,
    pub(crate) minimum: f32,
    pub(crate) maximum: f32,
    pub(crate) logarithmic: bool,
}

pub(crate) const HALL_REVERB_PARAMS: [FxFloatSpec; 12] = [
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

pub(crate) const PLATE_REVERB_PARAMS: [FxFloatSpec; 12] = [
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

pub(crate) const STEREO_CHORUS_PARAMS: [FxFloatSpec; 11] = [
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

pub(crate) const STEREO_DELAY_PARAMS: [FxFloatSpec; 9] = [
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
pub(crate) const DLY_MODES: &[&str] = &["Stereo", "Cross", "Mono"];
pub(crate) const DLY_FACTORS: &[&str] = &["1/4", "3/8", "1/2", "2/3", "1", "4/3", "3/2", "2", "3"];

pub(crate) fn fx_float_from_raw(raw: f32, spec: FxFloatSpec) -> f32 {
    if spec.logarithmic {
        spec.minimum * (spec.maximum / spec.minimum).powf(raw.clamp(0.0, 1.0))
    } else {
        spec.minimum + raw.clamp(0.0, 1.0) * (spec.maximum - spec.minimum)
    }
}

pub(crate) fn fx_float_to_raw(value: f32, spec: FxFloatSpec) -> f32 {
    if spec.logarithmic {
        (value.clamp(spec.minimum, spec.maximum) / spec.minimum).ln()
            / (spec.maximum / spec.minimum).ln()
    } else {
        (value.clamp(spec.minimum, spec.maximum) - spec.minimum)
            / (spec.maximum - spec.minimum)
    }
}

pub(crate) fn fx_type_name(effect_type: i32) -> &'static str {
    match effect_type {
        0 => "Hall Reverb",
        5 => "Plate Reverb",
        10 => "Stereo Delay",
        13 => "Stereo Chorus",
        _ => "Otro algoritmo",
    }
}

pub(crate) fn fx_expected_parameters(effect_type: i32) -> usize {
    if effect_type == 13 { 11 } else { 12 }
}

impl BusEq {
    pub(crate) fn new() -> Self {
        Self {
            on: true,
            seen: false,
            bands: std::array::from_fn(EqBand::new),
        }
    }
}

#[derive(Clone)]
pub(crate) struct ChannelEq {
    pub(crate) eq_on: bool,
    pub(crate) hpf_on: bool,
    pub(crate) hpf: f32,
    pub(crate) seen: bool,
    pub(crate) bands: [EqBand; 4],
}

impl ChannelEq {
    pub(crate) fn new() -> Self {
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
pub(crate) struct EqPreset {
    pub(crate) name: String,
    pub(crate) built_in: bool,
    pub(crate) state: ChannelEq,
}

#[derive(Clone)]
pub(crate) struct ChannelPreset {
    pub(crate) name: String,
    pub(crate) eq: ChannelEq,
    pub(crate) processing: ChannelProcessing,
    pub(crate) channel_name: Option<String>,
    pub(crate) channel_color: Option<i32>,
}

#[derive(Clone, Copy)]
pub(crate) struct GateState {
    pub(crate) on: bool,
    pub(crate) mode: i32,
    pub(crate) threshold: f32,
    pub(crate) range: f32,
    pub(crate) attack: f32,
    pub(crate) hold: f32,
    pub(crate) release: f32,
}

impl GateState {
    pub(crate) fn new() -> Self {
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
pub(crate) struct DynamicsState {
    pub(crate) on: bool,
    pub(crate) mode: i32,
    pub(crate) detector: i32,
    pub(crate) envelope: i32,
    pub(crate) threshold: f32,
    pub(crate) ratio: i32,
    pub(crate) knee: f32,
    pub(crate) makeup: f32,
    pub(crate) attack: f32,
    pub(crate) hold: f32,
    pub(crate) release: f32,
    pub(crate) mix: f32,
    pub(crate) auto: bool,
}

impl DynamicsState {
    pub(crate) fn new() -> Self {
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
pub(crate) struct ChannelProcessing {
    pub(crate) seen: bool,
    pub(crate) trim: f32,
    pub(crate) invert: bool,
    pub(crate) pan: f32,
    pub(crate) dca_mask: i32,
    pub(crate) mute_mask: i32,
    pub(crate) gate: GateState,
    pub(crate) dynamics: DynamicsState,
}

impl ChannelProcessing {
    pub(crate) fn new() -> Self {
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
pub(crate) struct Strip {
    pub(crate) kind: StripKind,
    pub(crate) number: usize,
    pub(crate) name: String,
    pub(crate) color: i32,
    pub(crate) fader: f32,
    pub(crate) on: bool,
    pub(crate) solo: bool,
    pub(crate) seen: bool,
    pub(crate) meter: f32,
    pub(crate) meter_peak: f32,
    pub(crate) meter_peak_until: Instant,
    pub(crate) meter_updated_at: Instant,
    pub(crate) clip: bool,
    pub(crate) meter_seen: bool,
    pub(crate) gate_gr_db: f32,
    pub(crate) comp_gr_db: f32,
    pub(crate) gr_seen: bool,
    pub(crate) send_target: Option<usize>,
}

impl Strip {
    pub(crate) fn new(kind: StripKind, number: usize) -> Self {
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

    pub(crate) fn name_path(&self) -> String {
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

    pub(crate) fn color_path(&self) -> String {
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

    pub(crate) fn short_label(&self) -> String {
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

    pub(crate) fn fader_path(&self) -> String {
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

    pub(crate) fn on_path(&self) -> String {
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

    pub(crate) fn solo_path(&self) -> Option<String> {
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
pub(crate) enum Layer {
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
    pub(crate) fn label(self) -> &'static str {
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

    pub(crate) fn description(self) -> &'static str {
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

    pub(crate) fn range(self) -> std::ops::Range<usize> {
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
            Self::FxRack | Self::Ultranet | Self::XlrOut | Self::AuxOut | Self::Monitor | Self::Scenes | Self::Rta => 0..0,
        }
    }
}

pub(crate) fn fx_source_name(source: i32) -> String {
    match source {
        0 => "Insert".into(),
        1..=16 => format!("Mix Bus {:02}", source),
        17 => "Main C / Mono".into(),
        _ => "Desconocido".into(),
    }
}

pub(crate) fn fx_enum_selected(slot: &FxSlot, index: usize, options: &[&str]) -> usize {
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
pub(crate) enum OutputKind {
    Xlr,
    Aux,
    Ultranet,
}

#[derive(Clone)]
pub(crate) struct OutputRoute {
    pub(crate) kind: OutputKind,
    pub(crate) number: usize,
    pub(crate) source: i32,
    pub(crate) tap: i32,
    pub(crate) invert: bool,
    pub(crate) seen: bool,
}

impl OutputRoute {
    pub(crate) fn new(kind: OutputKind, number: usize) -> Self {
        Self {
            kind,
            number,
            source: 0,
            tap: 8,
            invert: false,
            seen: false,
        }
    }
    pub(crate) fn source_path(&self) -> String {
        let family = match self.kind {
            OutputKind::Xlr => "main",
            OutputKind::Aux => "aux",
            OutputKind::Ultranet => "p16",
        };
        format!("/outputs/{family}/{:02}/src", self.number)
    }
    pub(crate) fn tap_path(&self) -> String {
        let family = match self.kind {
            OutputKind::Xlr => "main",
            OutputKind::Aux => "aux",
            OutputKind::Ultranet => "p16",
        };
        format!("/outputs/{family}/{:02}/pos", self.number)
    }
    pub(crate) fn invert_path(&self) -> String {
        let family = match self.kind {
            OutputKind::Xlr => "main",
            OutputKind::Aux => "aux",
            OutputKind::Ultranet => "p16",
        };
        format!("/outputs/{family}/{:02}/invert", self.number)
    }
    pub(crate) fn label(&self) -> String {
        match self.kind {
            OutputKind::Xlr => format!("XLR {:02}", self.number),
            OutputKind::Aux => format!("AUX OUT {:02}", self.number),
            OutputKind::Ultranet => format!("P16 {:02}", self.number),
        }
    }
}

pub(crate) fn all_routes() -> Vec<OutputRoute> {
    (1..=16)
        .map(|n| OutputRoute::new(OutputKind::Ultranet, n))
        .chain((1..=8).map(|n| OutputRoute::new(OutputKind::Xlr, n)))
        .chain((1..=6).map(|n| OutputRoute::new(OutputKind::Aux, n)))
        .collect()
}

pub(crate) fn output_source_name(value: i32) -> String {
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

pub(crate) fn output_tap_name(value: i32) -> &'static str {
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

pub(crate) fn all_strips() -> Vec<Strip> {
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









