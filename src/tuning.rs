#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TurboSpec {
    StockHt18s,
    SingleLargeTurbo,
}

impl TurboSpec {
    pub fn label(self) -> &'static str {
        match self {
            TurboSpec::StockHt18s => "STOCK HT18S",
            TurboSpec::SingleLargeTurbo => "SINGLE T04Z",
        }
    }

    pub fn toggle(self) -> Self {
        match self {
            TurboSpec::StockHt18s => TurboSpec::SingleLargeTurbo,
            TurboSpec::SingleLargeTurbo => TurboSpec::StockHt18s,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PortSpec {
    StockS5,
    StreetPort,
    BridgePort,
}

impl PortSpec {
    pub fn label(self) -> &'static str {
        match self {
            PortSpec::StockS5 => "STOCK S5",
            PortSpec::StreetPort => "STREET PORT",
            PortSpec::BridgePort => "BRIDGE PORT",
        }
    }

    pub fn next(self) -> Self {
        match self {
            PortSpec::StockS5 => PortSpec::StreetPort,
            PortSpec::StreetPort => PortSpec::BridgePort,
            PortSpec::BridgePort => PortSpec::StockS5,
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct BuildConfig {
    pub turbo: TurboSpec,
    pub port: PortSpec,
    pub free_flow_exhaust_and_bov: bool,
    pub lightweight_flywheel: bool,
    // Live ECU map parameters
    pub wastegate_boost_bar: f32,
    pub target_boost_afr: f32,
    pub idle_rpm: f32,
    pub port_lope_amount: f32,
    pub rev_limit_rpm: f32,
    pub fuel_cut_defender: bool,
}

impl Default for BuildConfig {
    fn default() -> Self {
        Self {
            fuel_cut_defender: false,
            turbo: TurboSpec::StockHt18s,
            port: PortSpec::StockS5,
            free_flow_exhaust_and_bov: false,
            lightweight_flywheel: false,
            wastegate_boost_bar: 0.58,
            target_boost_afr: 11.4,
            idle_rpm: 850.0,
            port_lope_amount: 1.0,
            rev_limit_rpm: 8500.0,
        }
    }
}

impl BuildConfig {
    pub fn apply_preset_stock(&mut self) {
        *self = Self::default();
    }

    pub fn apply_preset_street_build(&mut self) {
        self.turbo = TurboSpec::StockHt18s;
        self.port = PortSpec::StreetPort;
        self.free_flow_exhaust_and_bov = true;
        self.lightweight_flywheel = true;
        self.wastegate_boost_bar = 0.78;
        self.target_boost_afr = 11.2;
        self.idle_rpm = 950.0;
        self.port_lope_amount = 1.65;
        self.rev_limit_rpm = 8800.0;
    }

    pub fn apply_preset_big_single(&mut self) {
        self.turbo = TurboSpec::SingleLargeTurbo;
        self.port = PortSpec::BridgePort;
        self.free_flow_exhaust_and_bov = true;
        self.lightweight_flywheel = true;
        self.wastegate_boost_bar = 1.15;
        self.target_boost_afr = 10.9;
        self.idle_rpm = 1150.0;
        self.port_lope_amount = 2.6;
        self.rev_limit_rpm = 9200.0;
    }

    pub fn max_boost_bar(&self) -> f32 {
        let cap = match self.turbo {
            TurboSpec::StockHt18s => 0.85,
            TurboSpec::SingleLargeTurbo => 1.45,
        };
        self.wastegate_boost_bar.clamp(0.15, cap)
    }

    pub fn spool_threshold_rpm(&self) -> f32 {
        match self.turbo {
            TurboSpec::StockHt18s => 2000.0,
            TurboSpec::SingleLargeTurbo => 3300.0,
        }
    }

    pub fn spool_span_rpm(&self) -> f32 {
        match self.turbo {
            TurboSpec::StockHt18s => 2700.0,
            TurboSpec::SingleLargeTurbo => 3400.0,
        }
    }

    pub fn spool_rate(&self) -> f32 {
        match self.turbo {
            TurboSpec::StockHt18s => if self.free_flow_exhaust_and_bov { 3.3 } else { 2.8 },
            TurboSpec::SingleLargeTurbo => if self.free_flow_exhaust_and_bov { 2.3 } else { 1.85 },
        }
    }

    pub fn rpm_accel_multiplier(&self) -> f32 {
        let port_mul = match self.port {
            PortSpec::StockS5 => 1.0,
            PortSpec::StreetPort => 1.08,
            PortSpec::BridgePort => 1.16,
        };
        let fw_mul = if self.lightweight_flywheel { 1.26 } else { 1.0 };
        port_mul * fw_mul
    }

    pub fn torque_multiplier(&self) -> f32 {
        let port_mul = match self.port {
            PortSpec::StockS5 => 1.0,
            PortSpec::StreetPort => 1.07,
            PortSpec::BridgePort => 1.14,
        };
        let exh_mul = if self.free_flow_exhaust_and_bov { 1.06 } else { 1.0 };
        port_mul * exh_mul
    }

    pub fn lope_gain(&self) -> f32 {
        let base_port = match self.port {
            PortSpec::StockS5 => 0.55,
            PortSpec::StreetPort => 1.15,
            PortSpec::BridgePort => 2.1,
        };
        (base_port * self.port_lope_amount).clamp(0.0, 4.0)
    }
}
