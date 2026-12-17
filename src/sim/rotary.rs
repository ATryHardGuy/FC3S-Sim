use crate::sim::drivetrain::Drivetrain;
use crate::telemetry::{ControlInput, IgnitionState, TelemetryFrame, TelemetrySource};
use crate::tuning::{BuildConfig, PortSpec, TurboSpec};

pub struct RotaryEngine {
    pub ignition: IgnitionState,
    state_timer: f32,
    pub rpm: f32,
    pub throttle: f32,
    prev_throttle: f32,
    pub boost_bar: f32,
    pub bov_vent: f32,
    pub exhaust_pop: f32,
    pop_cooldown: f32,
    pub coolant_temp_c: f32,
    pub oil_pressure_psi: f32,
    pub afr: f32,
    rev_limit_timer: f32,
    idle_lope_phase: f32,
    stall_bog_timer: f32,
    pub config: BuildConfig,
    pub drivetrain: Drivetrain,
}

impl RotaryEngine {
    pub fn new() -> Self {
        Self {
            ignition: IgnitionState::Off,
            state_timer: 0.0,
            rpm: 0.0,
            throttle: 0.0,
            prev_throttle: 0.0,
            boost_bar: 0.0,
            bov_vent: 0.0,
            exhaust_pop: 0.0,
            pop_cooldown: 0.0,
            coolant_temp_c: 24.0,
            oil_pressure_psi: 0.0,
            afr: 14.7,
            rev_limit_timer: 0.0,
            idle_lope_phase: 0.0,
            stall_bog_timer: 0.0,
            config: BuildConfig::default(),
            drivetrain: Drivetrain::new(),
        }
    }

    pub fn step_physics(
        &mut self,
        dt: f32,
        throttle_input: f32,
        brake_input: f32,
        clutch_input: f32,
    ) -> TelemetryFrame {
        self.prev_throttle = self.throttle;
        self.throttle = throttle_input.clamp(0.0, 1.0);
        self.drivetrain.brake = brake_input.clamp(0.0, 1.0);
        self.drivetrain.clutch = clutch_input.clamp(0.0, 1.0);
        self.state_timer += dt;

        let mut bulb_check = false;
        let mut rev_limit_cut = false;
        let mut fuel_cut_active = false;
        let mut engine_torque_nm = 0.0;
        let mut combustion_intensity = 0.0;
        let mut clutch_slip = 0.0;

        let max_boost = self.config.max_boost_bar();
        let rev_limit = self.config.rev_limit_rpm.clamp(6500.0, 9600.0);
        let idle_target = self.config.idle_rpm.clamp(700.0, 1600.0);

        match self.ignition {
            IgnitionState::Off | IgnitionState::Stalled => {
                self.rpm = (self.rpm - 1800.0 * dt).max(0.0);
                self.boost_bar += (0.0 - self.boost_bar) * (5.0 * dt).min(1.0);
                self.bov_vent = (self.bov_vent - 3.5 * dt).max(0.0);
                self.exhaust_pop = (self.exhaust_pop - 6.5 * dt).max(0.0);
                self.coolant_temp_c += (24.0 - self.coolant_temp_c) * (0.02 * dt);
                self.oil_pressure_psi += (0.0 - self.oil_pressure_psi) * (4.0 * dt).min(1.0);
                self.afr += (14.7 - self.afr) * (3.0 * dt).min(1.0);
                self.stall_bog_timer = 0.0;
            }
            IgnitionState::KeyOnSweep => {
                bulb_check = true;
                self.exhaust_pop = (self.exhaust_pop - 6.5 * dt).max(0.0);
                if self.state_timer >= 1.8 {
                    self.ignition = IgnitionState::Cranking;
                    self.state_timer = 0.0;
                }
            }
            IgnitionState::Cranking => {
                bulb_check = true;
                self.exhaust_pop = (self.exhaust_pop - 6.5 * dt).max(0.0);
                self.rpm += (340.0 - self.rpm) * (8.0 * dt).min(1.0);
                self.oil_pressure_psi += (18.0 - self.oil_pressure_psi) * (3.0 * dt).min(1.0);
                self.afr += (13.8 - self.afr) * (4.0 * dt).min(1.0);
                if self.state_timer >= 0.95 {
                    self.ignition = IgnitionState::Running;
                    self.state_timer = 0.0;
                    self.rpm = (idle_target + 250.0).min(rev_limit - 500.0);
                    self.stall_bog_timer = 0.0;
                }
            }
            IgnitionState::Running => {
                let lope_gain = self.config.lope_gain();
                self.idle_lope_phase += dt * (11.0 + lope_gain * 2.2);
                let idle_lope = if self.throttle < 0.05 {
                    self.idle_lope_phase.sin() * (32.0 * lope_gain)
                } else {
                    0.0
                };

                if self.rev_limit_timer > 0.0 {
                    self.rev_limit_timer -= dt;
                    rev_limit_cut = true;
                } else if self.rpm >= rev_limit {
                    self.rev_limit_timer = 0.08;
                    rev_limit_cut = true;
                }

                // Thermal & oil protection trim above 105 C coolant
                let heat_excess = (self.coolant_temp_c - 105.0).max(0.0);
                let thermal_boost_trim = (1.0 - heat_excess * 0.025).clamp(0.55, 1.0);
                let thermal_torque_trim = (1.0 - heat_excess * 0.018).clamp(0.65, 1.0);

                let rpm_norm = (self.rpm / rev_limit).clamp(0.0, 1.1);
                let port_vac_offset = match self.config.port {
                    PortSpec::StreetPort => 0.04,
                    PortSpec::BridgePort => 0.09,
                    _ => 0.0,
                };
                let decel_vac = (-0.48 - rpm_norm * 0.16 + port_vac_offset).clamp(-0.66, -0.35);
                let idle_vac = (-0.58 + port_vac_offset).clamp(-0.62, -0.44);

                // Stock S5 turbo tapers slightly at high RPM; large single holds boost better up top
                let is_large_turbo = matches!(self.config.turbo, TurboSpec::SingleLargeTurbo);
                let rpm_taper = if is_large_turbo {
                    if self.rpm > 7800.0 {
                        1.0 - ((self.rpm - 7800.0) / 6000.0) * 0.08
                    } else {
                        1.0
                    }
                } else if self.rpm > 5200.0 {
                    1.0 - ((self.rpm - 5200.0) / 4200.0) * 0.24
                } else {
                    1.0
                }
                .clamp(0.70, 1.0);

                let effective_max_boost = max_boost * rpm_taper * thermal_boost_trim;
                let spool_start = self.config.spool_threshold_rpm();
                let spool_span = self.config.spool_span_rpm();

                let target_boost = if rev_limit_cut {
                    -0.25
                } else if self.throttle < 0.06 {
                    if self.rpm > idle_target + 800.0 {
                        decel_vac
                    } else {
                        idle_vac
                    }
                } else if self.throttle < 0.65 {
                    let part_t = ((self.throttle - 0.06) / 0.59).clamp(0.0, 1.0);
                    let base_vac = idle_vac * (1.0 - rpm_norm * 0.35);
                    let mild_spool = if self.rpm > spool_start {
                        ((self.rpm - spool_start) / spool_span).clamp(0.0, 1.0)
                            * (effective_max_boost * 0.35)
                    } else {
                        0.0
                    };
                    base_vac + part_t * (0.04 + mild_spool - base_vac)
                } else if self.rpm > spool_start {
                    let high_t = ((self.throttle - 0.65) / 0.35).clamp(0.0, 1.0);
                    let spool_factor = ((self.rpm - spool_start) / spool_span).clamp(0.0, 1.0);
                    let vac_floor = -0.22 * (1.0 - high_t);
                    vac_floor + (effective_max_boost * high_t - vac_floor) * spool_factor
                } else {
                    -0.18 + self.throttle * 0.16
                };

                let throttle_drop = self.prev_throttle - self.throttle;
                let bov_threshold = if self.config.free_flow_exhaust_and_bov {
                    0.05
                } else {
                    0.12
                };
                if throttle_drop > 0.32 && self.boost_bar > bov_threshold {
                    let vent_scale = if self.config.free_flow_exhaust_and_bov {
                        1.25
                    } else {
                        0.85
                    };
                    self.bov_vent = ((self.boost_bar / max_boost.max(0.2)) * vent_scale).clamp(0.25, 1.0);
                }
                let bov_decay = if self.config.free_flow_exhaust_and_bov { 1.9 } else { 3.2 };
                self.bov_vent = (self.bov_vent - bov_decay * dt).max(0.0);

                // S5 Factory Fuel Cut (~0.60 bar) unless Fuel Cut Defender is active
                let fcd_active = self.config.fuel_cut_defender || is_large_turbo;
                if !fcd_active && self.boost_bar > 0.60 && self.throttle > 0.55 {
                    fuel_cut_active = true;
                    self.exhaust_pop = self.exhaust_pop.max(0.75);
                }

                // Exhaust pop / decel afterfire when lifting off at elevated RPM or hitting cut
                if self.pop_cooldown > 0.0 {
                    self.pop_cooldown = (self.pop_cooldown - dt).max(0.0);
                }
                let port_pop_bonus = match self.config.port {
                    PortSpec::StreetPort => 1.05,
                    PortSpec::BridgePort => 1.45,
                    _ => 0.55,
                };
                let exhaust_pop_bonus = if self.config.free_flow_exhaust_and_bov { 1.35 } else { 0.45 };
                let lift_pop = (throttle_drop > 0.28 && self.rpm > 3000.0)
                    || (self.throttle < 0.08 && self.rpm > 3500.0 && self.pop_cooldown <= 0.001)
                    || rev_limit_cut
                    || fuel_cut_active;

                if lift_pop && self.pop_cooldown <= 0.0 {
                    let rpm_factor = ((self.rpm - 2600.0) / 5600.0).clamp(0.22, 1.15);
                    let intensity = (rpm_factor * port_pop_bonus * exhaust_pop_bonus).clamp(0.25, 1.0);
                    self.exhaust_pop = self.exhaust_pop.max(intensity);
                    self.pop_cooldown = (0.24 - (self.rpm / 9000.0) * 0.13).clamp(0.08, 0.25);
                }
                self.exhaust_pop = (self.exhaust_pop - 5.2 * dt).max(0.0);

                let spool_rate = if target_boost > self.boost_bar {
                    self.config.spool_rate()
                } else {
                    6.8
                };
                self.boost_bar += (target_boost - self.boost_bar) * (spool_rate * dt).min(1.0);
                self.boost_bar = self.boost_bar.clamp(-0.68, effective_max_boost.max(0.0));

                let peak_rpm = if is_large_turbo { 5800.0 } else { 4800.0 };
                let base_curve = 140.0
                    + 115.0 * (1.0 - ((self.rpm - peak_rpm) / 4800.0).powi(2)).max(0.2);
                let boost_mult = 1.0 + self.boost_bar.max(0.0) * 0.65;
                engine_torque_nm = if rev_limit_cut || fuel_cut_active {
                    -42.0
                } else if self.throttle < 0.04 && self.rpm > idle_target + 400.0 {
                    -22.0 - rpm_norm * 36.0
                } else {
                    base_curve
                        * boost_mult
                        * self.config.torque_multiplier()
                        * thermal_torque_trim
                        * self.throttle
                };

                let effective_throttle = if rev_limit_cut || fuel_cut_active {
                    0.0
                } else {
                    self.throttle
                };
                let span_above_idle = (rev_limit + 100.0 - idle_target).max(1000.0);
                let free_rpm_target = idle_target + idle_lope + effective_throttle * span_above_idle;
                let engagement = if self.drivetrain.gear != 0 {
                    (1.0 - self.drivetrain.clutch).clamp(0.0, 1.0)
                } else {
                    0.0
                };

                let accel_mul = self.config.rpm_accel_multiplier();
                let rpm_rate = if effective_throttle > 0.1 {
                    5.2 * accel_mul
                } else {
                    3.2 * (0.9 + 0.1 * accel_mul)
                };
                let free_rpm = self.rpm + (free_rpm_target - self.rpm) * (rpm_rate * dt).min(1.0);

                if let Some(wheel_rpm) = self.drivetrain.coupled_rpm() {
                    if engagement > 0.05 {
                        let mismatch = (free_rpm - wheel_rpm).abs();
                        clutch_slip = ((mismatch / 2400.0) * engagement).clamp(0.0, 1.0);

                        let target_coupled = wheel_rpm.max(0.0);
                        self.rpm = free_rpm * (1.0 - engagement) + target_coupled * engagement;

                        if engagement > 0.65 && wheel_rpm < 520.0 && self.throttle < 0.08 {
                            self.stall_bog_timer += dt;
                            self.rpm = self.rpm.min(580.0 - self.stall_bog_timer * 240.0).max(0.0);
                            if self.stall_bog_timer > 0.45 {
                                self.ignition = IgnitionState::Stalled;
                                self.rpm = 0.0;
                            }
                        } else {
                            self.stall_bog_timer = (self.stall_bog_timer - dt * 2.0).max(0.0);
                        }

                        if rev_limit_cut {
                            self.rpm = self.rpm.min(rev_limit - 80.0);
                        }
                    } else {
                        self.rpm = free_rpm;
                        self.stall_bog_timer = 0.0;
                    }
                } else {
                    self.rpm = free_rpm;
                    self.stall_bog_timer = 0.0;
                }

                combustion_intensity = if rev_limit_cut || fuel_cut_active || self.ignition == IgnitionState::Stalled {
                    0.08
                } else {
                    (0.18 + effective_throttle * 0.55 + self.boost_bar.max(0.0) * 0.35).clamp(0.0, 1.0)
                };

                // Heat climbs faster under boost/high RPM, sheds gradually when cruising/idling
                let load_heat = self.boost_bar.max(0.0) * 18.0 + rpm_norm * 10.0 + self.throttle * 6.0;
                let target_temp = 84.0 + load_heat;
                let temp_rate = if self.coolant_temp_c < target_temp { 0.14 } else { 0.05 };
                self.coolant_temp_c += (target_temp - self.coolant_temp_c) * temp_rate * dt;

                let target_oil = (22.0 + (self.rpm / 8000.0) * 72.0 - (self.coolant_temp_c - 80.0).max(0.0) * 0.35)
                    .clamp(12.0, 110.0);
                self.oil_pressure_psi += (target_oil - self.oil_pressure_psi) * (4.0 * dt).min(1.0);

                let target_afr = if fuel_cut_active {
                    16.4
                } else if self.boost_bar > -0.02 {
                    let boost_frac = ((self.boost_bar + 0.02) / (max_boost + 0.02).max(0.22)).clamp(0.0, 1.0);
                    13.6 - boost_frac * (13.6 - self.config.target_boost_afr.clamp(10.5, 13.6))
                } else if self.exhaust_pop > 0.25 {
                    12.4
                } else if self.throttle < 0.05 && self.rpm > idle_target + 600.0 {
                    15.9 + (rpm_norm * 0.6).min(0.6)
                } else if self.throttle < 0.10 {
                    14.6 + lope_gain * 0.25
                } else {
                    14.7 - self.throttle * 1.15
                };
                self.afr += (target_afr - self.afr) * (5.5 * dt).min(1.0);
            }
        }

        let speed_kmh = self.drivetrain.update(dt, engine_torque_nm);
        let buzzer_threshold = (rev_limit - 1000.0).max(5500.0);
        let redline_buzzer = self.ignition == IgnitionState::Running && self.rpm >= buzzer_threshold;
        let stalled = self.ignition == IgnitionState::Stalled;

        TelemetryFrame {
            ignition: self.ignition,
            rpm: self.rpm,
            speed_kmh,
            boost_bar: self.boost_bar,
            afr: self.afr,
            oil_pressure_psi: self.oil_pressure_psi,
            coolant_temp_c: self.coolant_temp_c,
            engine_torque_nm,
            gear: self.drivetrain.gear,
            clutch: self.drivetrain.clutch,
            clutch_slip,
            throttle: self.throttle,
            bov_vent: self.bov_vent,
            exhaust_pop: self.exhaust_pop,
            combustion_intensity,
            redline_buzzer,
            rev_limit_cut: rev_limit_cut || fuel_cut_active,
            bulb_check,
            oil_warning: bulb_check || stalled || (self.ignition == IgnitionState::Running && self.oil_pressure_psi < 16.0),
            overheat_warning: bulb_check || self.coolant_temp_c > 105.0,
            shift_light: bulb_check || (self.ignition == IgnitionState::Running && self.rpm >= buzzer_threshold - 300.0),
            stalled,
        }
    }

    pub fn sweep_factor_internal(&self) -> f32 {
        if self.ignition != IgnitionState::KeyOnSweep {
            return 0.0;
        }
        let t = (self.state_timer / 1.8).clamp(0.0, 1.0);
        if t < 0.5 {
            t * 2.0
        } else {
            (1.0 - t) * 2.0
        }
    }
}

impl TelemetrySource for RotaryEngine {
    fn step(&mut self, dt: f32, input: ControlInput) -> TelemetryFrame {
        self.step_physics(dt, input.throttle, input.brake, input.clutch)
    }

    fn toggle_ignition(&mut self) {
        self.state_timer = 0.0;
        self.ignition = match self.ignition {
            IgnitionState::Off | IgnitionState::Stalled => IgnitionState::Cranking,
            IgnitionState::KeyOnSweep => IgnitionState::Cranking,
            IgnitionState::Cranking | IgnitionState::Running => IgnitionState::Off,
        };
    }

    fn shift_up(&mut self) {
        self.drivetrain.shift_up();
    }

    fn shift_down(&mut self) {
        self.drivetrain.shift_down();
    }

    fn sweep_factor(&self) -> f32 {
        self.sweep_factor_internal()
    }

    fn source_name(&self) -> &'static str {
        "13B-T SIM"
    }

    fn build_config(&self) -> Option<&BuildConfig> {
        Some(&self.config)
    }

    fn build_config_mut(&mut self) -> Option<&mut BuildConfig> {
        Some(&mut self.config)
    }
}
