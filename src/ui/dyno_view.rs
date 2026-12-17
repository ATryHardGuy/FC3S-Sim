use crate::telemetry::TelemetryFrame;
use crate::tuning::BuildConfig;
use macroquad::prelude::*;

#[derive(Debug, Clone, Copy)]
pub struct DynoPoint {
    pub rpm: f32,
    pub hp: f32,
    pub torque_nm: f32,
}

#[derive(Debug, Clone)]
pub struct DynoPull {
    pub label: String,
    pub color: Color,
    pub points: Vec<DynoPoint>,
    pub peak_hp: f32,
    pub peak_torque_nm: f32,
}

pub struct DynoView {
    pub pulls: Vec<DynoPull>,
    active_pull_idx: Option<usize>,
    locked_gear: i8,
}

impl DynoView {
    pub fn new() -> Self {
        Self {
            pulls: Vec::new(),
            active_pull_idx: None,
            locked_gear: 3,
        }
    }

    pub fn start_or_reset_pull(&mut self, cfg: Option<&BuildConfig>, gear: i8) {
        self.locked_gear = if gear > 0 { gear } else { 3 };
        let label = match cfg {
            Some(c) => format!("{} / {} ({:+.2}b)", c.turbo.label(), c.port.label(), c.wastegate_boost_bar),
            None => format!("GEAR {} PULL", self.locked_gear),
        };
        let palette = [
            Color::from_rgba(255, 152, 38, 255),
            Color::from_rgba(85, 215, 255, 255),
            Color::from_rgba(120, 240, 145, 255),
            Color::from_rgba(255, 90, 140, 255),
        ];
        let color = palette[self.pulls.len() % palette.len()];

        // Keep up to 4 overlay curves for clean comparison
        if self.pulls.len() >= 4 {
            self.pulls.remove(0);
        }

        self.pulls.push(DynoPull {
            label,
            color,
            points: Vec::new(),
            peak_hp: 0.0,
            peak_torque_nm: 0.0,
        });
        self.active_pull_idx = Some(self.pulls.len() - 1);
    }

    pub fn clear_pulls(&mut self) {
        self.pulls.clear();
        self.active_pull_idx = None;
    }

    pub fn record_frame(&mut self, frame: &TelemetryFrame) {
        if frame.throttle > 0.5 && frame.rpm > 1200.0 && frame.engine_torque_nm > 0.0 {
            if self.active_pull_idx.is_none() {
                self.start_or_reset_pull(None, frame.gear);
            }
            if let Some(idx) = self.active_pull_idx {
                if let Some(pull) = self.pulls.get_mut(idx) {
                    // HP = Torque (Nm) * RPM / 7127.0
                    let hp = (frame.engine_torque_nm * frame.rpm) / 7127.0;
                    if hp > pull.peak_hp {
                        pull.peak_hp = hp;
                    }
                    if frame.engine_torque_nm > pull.peak_torque_nm {
                        pull.peak_torque_nm = frame.engine_torque_nm;
                    }
                    let should_push = match pull.points.last() {
                        Some(last) => (frame.rpm - last.rpm).abs() >= 45.0,
                        None => true,
                    };
                    if should_push {
                        pull.points.push(DynoPoint {
                            rpm: frame.rpm,
                            hp,
                            torque_nm: frame.engine_torque_nm,
                        });
                    }
                }
            }
        } else if frame.throttle < 0.15 {
            self.active_pull_idx = None;
        }
    }

    pub fn draw(&self, frame: &TelemetryFrame, cfg: Option<&BuildConfig>, audio_muted: bool) {
        let w = screen_width();
        let h = screen_height();
        let s = (w / 1280.0).min(h / 720.0);

        clear_background(Color::from_rgba(13, 14, 17, 255));

        let amber = Color::from_rgba(255, 152, 38, 255);
        let cyan = Color::from_rgba(95, 215, 255, 255);
        let grid_col = Color::from_rgba(32, 34, 40, 255);
        let text_bright = Color::from_rgba(235, 230, 220, 255);
        let text_muted = Color::from_rgba(165, 165, 175, 235);

        // Header bar
        draw_rectangle(20.0 * s, 16.0 * s, w - 40.0 * s, 56.0 * s, Color::from_rgba(20, 21, 26, 240));
        draw_rectangle_lines(20.0 * s, 16.0 * s, w - 40.0 * s, 56.0 * s, 1.8 * s, amber);
        draw_text(
            "13B-T INTERACTIVE DYNO MODE  [D] CLUSTER   [C] NEW PULL   [X] CLEAR CURVES",
            32.0 * s,
            39.0 * s,
            15.0 * s,
            amber,
        );
        let live_hp = ((frame.engine_torque_nm * frame.rpm) / 7127.0).max(0.0);
        let status = format!(
            "LIVE: {:5.1} HP  |  {:5.1} Nm  |  {:4.0} RPM  |  BOOST {:+4.2} BAR  |  GEAR {}",
            live_hp, frame.engine_torque_nm.max(0.0), frame.rpm, frame.boost_bar, frame.gear
        );
        draw_text(&status, 32.0 * s, 60.0 * s, 13.5 * s, text_bright);

        // Main plot box
        let plot_x = 85.0 * s;
        let plot_y = 92.0 * s;
        let plot_w = w - 410.0 * s;
        let plot_h = h - 155.0 * s;

        draw_rectangle(plot_x, plot_y, plot_w, plot_h, Color::from_rgba(10, 11, 14, 245));
        draw_rectangle_lines(plot_x, plot_y, plot_w, plot_h, 2.0 * s, Color::from_rgba(70, 72, 82, 255));

        let max_rpm = 9500.0;
        let min_rpm = 1000.0;
        let max_power_or_torque = 600.0; // Scales both HP and Nm cleanly

        // Horizontal & vertical grid lines
        for row in 0..=6 {
            let frac = row as f32 / 6.0;
            let gy = plot_y + plot_h * (1.0 - frac);
            draw_line(plot_x, gy, plot_x + plot_w, gy, 1.0, grid_col);
            let val = (frac * max_power_or_torque) as i32;
            draw_text(
                &format!("{val}"),
                plot_x - 42.0 * s,
                gy + 4.0 * s,
                13.0 * s,
                text_muted,
            );
        }

        for col in 1..=8 {
            let rpm_tick = (col * 1000) as f32;
            let frac = ((rpm_tick - min_rpm) / (max_rpm - min_rpm)).clamp(0.0, 1.0);
            let gx = plot_x + plot_w * frac;
            draw_line(gx, plot_y, gx, plot_y + plot_h, 1.0, grid_col);
            draw_text(
                &format!("{}k", col),
                gx - 8.0 * s,
                plot_y + plot_h + 18.0 * s,
                13.0 * s,
                text_muted,
            );
        }

        draw_text("HP / Nm", plot_x - 52.0 * s, plot_y - 8.0 * s, 12.5 * s, amber);
        draw_text("ENGINE SPEED (RPM)", plot_x + plot_w * 0.45, plot_y + plot_h + 36.0 * s, 13.0 * s, text_bright);

        // Plot each recorded pull (solid = HP, dashed/secondary = Torque Nm)
        for pull in &self.pulls {
            if pull.points.len() < 2 {
                continue;
            }
            for i in 0..(pull.points.len() - 1) {
                let p0 = pull.points[i];
                let p1 = pull.points[i + 1];

                let x0 = plot_x + ((p0.rpm - min_rpm) / (max_rpm - min_rpm)).clamp(0.0, 1.0) * plot_w;
                let x1 = plot_x + ((p1.rpm - min_rpm) / (max_rpm - min_rpm)).clamp(0.0, 1.0) * plot_w;

                // HP curve (solid bright)
                let hp_y0 = plot_y + plot_h - (p0.hp / max_power_or_torque).clamp(0.0, 1.0) * plot_h;
                let hp_y1 = plot_y + plot_h - (p1.hp / max_power_or_torque).clamp(0.0, 1.0) * plot_h;
                draw_line(x0, hp_y0, x1, hp_y1, 2.8 * s, pull.color);

                // Torque Nm curve (thinner cyan-tinted companion line)
                let trq_y0 = plot_y + plot_h - (p0.torque_nm / max_power_or_torque).clamp(0.0, 1.0) * plot_h;
                let trq_y1 = plot_y + plot_h - (p1.torque_nm / max_power_or_torque).clamp(0.0, 1.0) * plot_h;
                let trq_col = Color::from_rgba(cyan.r as u8, cyan.g as u8, cyan.b as u8, 175);
                draw_line(x0, trq_y0, x1, trq_y1, 1.8 * s, trq_col);
            }
        }

        // Right-hand comparison leaderboard
        let lx = plot_x + plot_w + 18.0 * s;
        let ly = plot_y;
        let lw = w - lx - 20.0 * s;
        let lh = plot_h;

        draw_rectangle(lx, ly, lw, lh, Color::from_rgba(18, 19, 24, 240));
        draw_rectangle_lines(lx, ly, lw, lh, 1.6 * s, Color::from_rgba(65, 68, 78, 255));
        draw_text("PULL COMPARISON", lx + 12.0 * s, ly + 24.0 * s, 14.0 * s, amber);
        draw_text("Solid: HP   Line: Torque (Nm)", lx + 12.0 * s, ly + 42.0 * s, 12.0 * s, cyan);

        if self.pulls.is_empty() {
            draw_text(
                "Hold [W] above 1200 RPM",
                lx + 12.0 * s,
                ly + 80.0 * s,
                13.0 * s,
                text_muted,
            );
            draw_text(
                "to log a dyno pull.",
                lx + 12.0 * s,
                ly + 98.0 * s,
                13.0 * s,
                text_muted,
            );
            draw_text(
                "Switch builds with [1]/[2]/[3]",
                lx + 12.0 * s,
                ly + 132.0 * s,
                12.5 * s,
                text_bright,
            );
            draw_text(
                "and press [C] for a new curve.",
                lx + 12.0 * s,
                ly + 150.0 * s,
                12.5 * s,
                text_bright,
            );
        } else {
            for (idx, pull) in self.pulls.iter().enumerate() {
                let row_y = ly + 72.0 * s + (idx as f32) * 76.0 * s;
                draw_rectangle(lx + 10.0 * s, row_y - 14.0 * s, 10.0 * s, 10.0 * s, pull.color);
                draw_text(&pull.label, lx + 26.0 * s, row_y - 4.0 * s, 12.5 * s, text_bright);
                draw_text(
                    &format!("Peak: {:5.1} HP  |  {:5.1} Nm", pull.peak_hp, pull.peak_torque_nm),
                    lx + 26.0 * s,
                    row_y + 14.0 * s,
                    12.5 * s,
                    text_muted,
                );
                draw_text(
                    &format!("Samples: {}", pull.points.len()),
                    lx + 26.0 * s,
                    row_y + 32.0 * s,
                    11.5 * s,
                    text_muted,
                );
            }
        }

        if let Some(c) = cfg {
            draw_text(
                &format!("Active: {} / {}", c.turbo.label(), c.port.label()),
                lx + 12.0 * s,
                ly + lh - 16.0 * s,
                12.0 * s,
                amber,
            );
        }

        let hud = format!(
            "[D] Back to Cluster   [V] Engine View   [U] Tuning Drawer   [W] Throttle Pull   [M] Audio: {}",
            if audio_muted { "MUTED" } else { "ON" }
        );
        draw_text(&hud, 22.0 * s, h - 14.0 * s, 15.0 * s, text_muted);
    }
}
