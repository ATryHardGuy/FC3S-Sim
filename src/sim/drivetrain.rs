#[derive(Debug, Clone)]
pub struct Drivetrain {
    pub gear: i8, // -1 = R, 0 = N, 1..=5 = gears
    pub clutch: f32, // 0.0 = engaged, 1.0 = depressed
    pub brake: f32,
    pub wheel_speed_kmh: f32,
    pub final_drive: f32,
}

impl Default for Drivetrain {
    fn default() -> Self {
        Self::new()
    }
}

impl Drivetrain {
    pub fn new() -> Self {
        Self {
            gear: 0,
            clutch: 0.0,
            brake: 0.0,
            wheel_speed_kmh: 0.0,
            final_drive: 4.10,
        }
    }

    pub fn gear_ratio(gear: i8) -> f32 {
        match gear {
            -1 => 3.625,
            1 => 3.483,
            2 => 2.015,
            3 => 1.391,
            4 => 1.000,
            5 => 0.719,
            _ => 0.0,
        }
    }

    pub fn shift_up(&mut self) {
        self.gear = (self.gear + 1).clamp(-1, 5);
    }

    pub fn shift_down(&mut self) {
        self.gear = (self.gear - 1).clamp(-1, 5);
    }

    pub fn coupled_rpm(&self) -> Option<f32> {
        let ratio = Self::gear_ratio(self.gear).abs();
        if ratio <= 0.001 {
            return None;
        }
        // ~0.625 m rolling tire diameter -> circumference ~1.9635 m
        let wheel_rps = (self.wheel_speed_kmh / 3.6) / 1.9635;
        Some((wheel_rps * ratio * self.final_drive * 60.0).max(0.0))
    }

    pub fn update(&mut self, dt: f32, engine_torque_nm: f32) -> f32 {
        let ratio = Self::gear_ratio(self.gear);
        let engagement = if self.gear != 0 {
            (1.0 - self.clutch).clamp(0.0, 1.0)
        } else {
            0.0
        };

        let drive_force_n = if ratio.abs() > 0.001 {
            let eff_torque = engine_torque_nm * ratio.abs() * self.final_drive * 0.88 * engagement;
            eff_torque / 0.3125
        } else {
            0.0
        };

        // Aero drag + rolling resistance + foot brake
        let v_ms = (self.wheel_speed_kmh / 3.6).max(0.0);
        let aero_drag = 0.42 * v_ms * v_ms;
        let rolling_drag = 145.0 + 1.8 * v_ms;
        let brake_force = self.brake * 4600.0;
        let dir = if ratio < 0.0 { -1.0 } else { 1.0 };

        let mass_kg = 1320.0;
        let net_accel = (dir * drive_force_n - dir.signum() * (aero_drag + rolling_drag + brake_force)) / mass_kg;
        let next_v = (v_ms + net_accel * dt).clamp(-12.0, 72.0);
        self.wheel_speed_kmh = next_v * 3.6;
        self.wheel_speed_kmh.abs()
    }
}
