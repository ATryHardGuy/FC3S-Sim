use crate::tuning::BuildConfig;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IgnitionState {
    Off,
    KeyOnSweep,
    Cranking,
    Running,
    Stalled,
}

#[derive(Debug, Clone, Copy)]
pub struct TelemetryFrame {
    pub ignition: IgnitionState,
    pub rpm: f32,
    pub speed_kmh: f32,
    pub boost_bar: f32,
    pub afr: f32,
    pub oil_pressure_psi: f32,
    pub coolant_temp_c: f32,
    pub engine_torque_nm: f32,
    pub gear: i8,
    pub clutch: f32,
    pub clutch_slip: f32,
    pub throttle: f32,
    pub bov_vent: f32,
    pub exhaust_pop: f32,
    pub combustion_intensity: f32,
    pub redline_buzzer: bool,
    pub rev_limit_cut: bool,
    pub bulb_check: bool,
    pub oil_warning: bool,
    pub overheat_warning: bool,
    pub shift_light: bool,
    pub stalled: bool,
}

impl Default for TelemetryFrame {
    fn default() -> Self {
        Self {
            ignition: IgnitionState::Off,
            rpm: 0.0,
            speed_kmh: 0.0,
            boost_bar: 0.0,
            afr: 14.7,
            oil_pressure_psi: 0.0,
            coolant_temp_c: 22.0,
            engine_torque_nm: 0.0,
            gear: 0,
            clutch: 0.0,
            clutch_slip: 0.0,
            throttle: 0.0,
            bov_vent: 0.0,
            exhaust_pop: 0.0,
            combustion_intensity: 0.0,
            redline_buzzer: false,
            rev_limit_cut: false,
            bulb_check: false,
            oil_warning: false,
            overheat_warning: false,
            shift_light: false,
            stalled: false,
        }
    }
}

#[derive(Debug, Clone, Copy, Default)]
pub struct ControlInput {
    pub throttle: f32,
    pub brake: f32,
    pub clutch: f32,
}

pub trait TelemetrySource {
    fn step(&mut self, dt: f32, input: ControlInput) -> TelemetryFrame;
    fn toggle_ignition(&mut self) {}
    fn shift_up(&mut self) {}
    fn shift_down(&mut self) {}
    fn sweep_factor(&self) -> f32 {
        0.0
    }
    fn source_name(&self) -> &'static str;
    fn build_config(&self) -> Option<&BuildConfig> {
        None
    }
    fn build_config_mut(&mut self) -> Option<&mut BuildConfig> {
        None
    }
}

pub struct SerialObdStubSource {
    last_frame: TelemetryFrame,
}

impl SerialObdStubSource {
    pub fn new() -> Self {
        let mut frame = TelemetryFrame::default();
        frame.ignition = IgnitionState::Running;
        frame.rpm = 900.0;
        frame.oil_pressure_psi = 24.0;
        frame.coolant_temp_c = 85.0;
        Self { last_frame: frame }
    }
}

impl TelemetrySource for SerialObdStubSource {
    fn step(&mut self, _dt: f32, _input: ControlInput) -> TelemetryFrame {
        self.last_frame
    }

    fn source_name(&self) -> &'static str {
        "SERIAL/OBD-II STUB"
    }
}
