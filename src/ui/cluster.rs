use crate::telemetry::TelemetryFrame;
use crate::tuning::BuildConfig;
use macroquad::prelude::*;
use std::f32::consts::PI;

pub type ClusterUI = ClusterView;

pub struct ClusterView {
    sweep_phase: f32,
    pub use_mph: bool,
}

impl ClusterView {
    pub fn new() -> Self {
        Self { sweep_phase: 0.0, use_mph: false }
    }

    pub fn update(&mut self, dt: f32, frame: &TelemetryFrame, sweep_factor: f32) {
        let _ = (dt, frame);
        self.sweep_phase = sweep_factor.clamp(0.0, 1.0);
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_dial_ticks(
        &self,
        center: Vec2,
        radius: f32,
        start_deg: f32,
        end_deg: f32,
        steps: usize,
        redline_from_step: Option<usize>,
        s: f32,
    ) {
        for i in 0..=steps {
            let t = i as f32 / steps.max(1) as f32;
            let deg = start_deg + (end_deg - start_deg) * t;
            let rad = deg.to_radians();
            let is_major = i % 2 == 0;
            let inner_r = radius * if is_major { 0.80 } else { 0.86 };
            let outer_r = radius * 0.94;
            let p0 = center + vec2(rad.cos() * inner_r, rad.sin() * inner_r);
            let p1 = center + vec2(rad.cos() * outer_r, rad.sin() * outer_r);
            let is_red = redline_from_step.map(|r| i >= r).unwrap_or(false);
            let col = if is_red {
                Color::from_rgba(255, 76, 38, 255)
            } else if is_major {
                Color::from_rgba(235, 225, 205, 240)
            } else {
                Color::from_rgba(165, 158, 146, 195)
            };
            let thick = if is_major { 2.4 * s } else { 1.4 * s };
            draw_line(p0.x, p0.y, p1.x, p1.y, thick, col);
        }
    }

    fn draw_needle(&self, center: Vec2, radius: f32, frac: f32, start_deg: f32, end_deg: f32, s: f32) {
        let clamped = frac.clamp(0.0, 1.0);
        let deg = start_deg + (end_deg - start_deg) * clamped;
        let rad = deg.to_radians();
        let tip = center + vec2(rad.cos() * radius * 0.83, rad.sin() * radius * 0.83);
        let tail = center - vec2(rad.cos() * radius * 0.14, rad.sin() * radius * 0.14);
        draw_line(tail.x, tail.y, tip.x, tip.y, 3.6 * s, Color::from_rgba(255, 72, 32, 255));
        draw_circle(center.x, center.y, 7.0 * s, Color::from_rgba(240, 232, 215, 255));
        draw_circle(center.x, center.y, 4.0 * s, Color::from_rgba(255, 148, 38, 255));
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_sub_gauge(
        &self,
        center: Vec2,
        radius: f32,
        frac: f32,
        title: &str,
        value_text: &str,
        min_lbl: &str,
        max_lbl: &str,
        warn: bool,
        s: f32,
    ) {
        let bezel_col = if warn {
            Color::from_rgba(255, 72, 32, 255)
        } else {
            Color::from_rgba(255, 148, 38, 225)
        };
        draw_circle(center.x, center.y, radius, Color::from_rgba(22, 24, 30, 245));
        draw_circle_lines(center.x, center.y, radius, 2.4 * s, bezel_col);
        draw_circle_lines(center.x, center.y, radius * 0.88, 1.1 * s, Color::from_rgba(95, 100, 114, 170));

        self.draw_dial_ticks(center, radius * 0.94, 135.0, 405.0, 8, None, s);
        self.draw_needle(center, radius * 0.90, frac, 135.0, 405.0, s);

        let title_col = if warn {
            Color::from_rgba(255, 92, 56, 255)
        } else {
            Color::from_rgba(242, 236, 224, 255)
        };
        draw_text(
            title,
            center.x - (title.len() as f32 * 3.4) * s,
            center.y + radius * 0.52,
            12.0 * s,
            title_col,
        );
        draw_text(
            value_text,
            center.x - (value_text.len() as f32 * 3.8) * s,
            center.y + radius * 0.76,
            13.0 * s,
            Color::from_rgba(255, 176, 72, 255),
        );
        draw_text(
            min_lbl,
            center.x - radius * 0.62,
            center.y + radius * 0.34,
            10.5 * s,
            Color::from_rgba(195, 190, 180, 225),
        );
        draw_text(
            max_lbl,
            center.x + radius * 0.32,
            center.y + radius * 0.34,
            10.5 * s,
            Color::from_rgba(195, 190, 180, 225),
        );
    }

    pub fn draw(&self, frame: &TelemetryFrame, cfg: Option<&BuildConfig>, audio_muted: bool) {
        let w = screen_width();
        let h = screen_height();
        let s = (w / 1280.0).min(h / 720.0);

        clear_background(Color::from_rgba(12, 13, 16, 255));

        // Cluster housing frame
        let panel_x = 90.0 * s;
        let panel_y = 68.0 * s;
        let panel_w = w - 180.0 * s;
        let panel_h = h - 148.0 * s;
        draw_rectangle(panel_x, panel_y, panel_w, panel_h, Color::from_rgba(18, 20, 25, 248));
        draw_rectangle_lines(panel_x, panel_y, panel_w, panel_h, 2.0 * s, Color::from_rgba(68, 72, 84, 220));

        // Top warning annunciators
        let ann_items = [
            ("OIL", frame.oil_warning),
            ("TEMP", frame.overheat_warning),
            ("SHIFT", frame.shift_light),
            ("BUZZ", frame.redline_buzzer),
            ("STALL", frame.stalled),
        ];
        let ann_start_x = panel_x + 46.0 * s;
        let ann_y = panel_y + 18.0 * s;
        for (idx, (label, active)) in ann_items.iter().enumerate() {
            let bx = ann_start_x + (idx as f32) * 148.0 * s;
            let bw = 126.0 * s;
            let bh = 28.0 * s;
            let bg = if *active {
                Color::from_rgba(155, 36, 18, 240)
            } else {
                Color::from_rgba(26, 28, 34, 220)
            };
            let border = if *active {
                Color::from_rgba(255, 92, 46, 255)
            } else {
                Color::from_rgba(78, 82, 94, 180)
            };
            draw_rectangle(bx, ann_y, bw, bh, bg);
            draw_rectangle_lines(bx, ann_y, bw, bh, 1.5 * s, border);
            let dot_col = if *active {
                Color::from_rgba(255, 120, 64, 255)
            } else {
                Color::from_rgba(95, 100, 112, 180)
            };
            draw_circle(bx + 16.0 * s, ann_y + bh * 0.5, 4.5 * s, dot_col);
            draw_text(
                label,
                bx + 28.0 * s,
                ann_y + bh * 0.68,
                13.0 * s,
                if *active {
                    Color::from_rgba(255, 240, 225, 255)
                } else {
                    Color::from_rgba(175, 175, 185, 210)
                },
            );
        }

        let mid_y = panel_y + panel_h * 0.46;
        let speedo_c = vec2(panel_x + panel_w * 0.21, mid_y);
        let tach_c = vec2(panel_x + panel_w * 0.52, mid_y);
        let oil_c = vec2(panel_x + panel_w * 0.81, mid_y - 72.0 * s);
        let water_c = vec2(panel_x + panel_w * 0.81, mid_y + 78.0 * s);

        let speedo_r = (panel_h * 0.30).min(156.0 * s);
        let tach_r = (panel_h * 0.36).min(192.0 * s);
        let sub_r = (panel_h * 0.145).min(74.0 * s);

        // Speedometer (0..240 km/h with clear high-speed tick spacing)
        draw_circle(speedo_c.x, speedo_c.y, speedo_r, Color::from_rgba(22, 24, 30, 248));
        draw_circle_lines(speedo_c.x, speedo_c.y, speedo_r, 2.5 * s, Color::from_rgba(255, 148, 38, 220));
        self.draw_dial_ticks(speedo_c, speedo_r * 0.95, 135.0, 405.0, 12, Some(10), s);
        for (idx, val) in [0, 40, 80, 120, 160, 200, 240].iter().enumerate() {
            let t = idx as f32 / 6.0;
            let rad = (135.0 + 270.0 * t).to_radians();
            let lr = speedo_r * 0.66;
            let txt = format!("{val}");
            let p = speedo_c + vec2(rad.cos() * lr, rad.sin() * lr);
            let col = if *val >= 200 {
                Color::from_rgba(255, 92, 56, 255)
            } else {
                Color::from_rgba(235, 226, 208, 235)
            };
            draw_text(&txt, p.x - 10.0 * s, p.y + 4.0 * s, 12.5 * s, col);
        }
        let disp_speed = if self.use_mph { frame.speed_kmh * 0.621371 } else { frame.speed_kmh };
        let max_scale = if self.use_mph { 160.0 } else { 240.0 };
        let speed_frac = ((disp_speed / max_scale) + self.sweep_phase * 0.25).clamp(0.0, 1.0);
        self.draw_needle(speedo_c, speedo_r * 0.92, speed_frac, 135.0, 405.0, s);
        draw_text(
            if self.use_mph { "MPH" } else { "KM/H" },
            speedo_c.x - 16.0 * s,
            speedo_c.y + speedo_r * 0.44,
            13.0 * s,
            Color::from_rgba(195, 190, 180, 230),
        );

        // Main Rotary Tachometer (0..9 x1000 RPM)
        let rev_cap = cfg.map(|c| c.rev_limit_rpm).unwrap_or(8500.0).clamp(6500.0, 9600.0);
        draw_circle(tach_c.x, tach_c.y, tach_r, Color::from_rgba(22, 24, 30, 248));
        draw_circle_lines(tach_c.x, tach_c.y, tach_r, 2.8 * s, Color::from_rgba(255, 148, 38, 240));
        self.draw_dial_ticks(tach_c, tach_r * 0.95, 135.0, 405.0, 18, Some(15), s);
        for k in 0..=9 {
            let t = k as f32 / 9.0;
            let rad = (135.0 + 270.0 * t).to_radians();
            let lr = tach_r * 0.70;
            let p = tach_c + vec2(rad.cos() * lr, rad.sin() * lr);
            let col = if k >= 8 {
                Color::from_rgba(255, 86, 48, 255)
            } else {
                Color::from_rgba(242, 234, 218, 245)
            };
            draw_text(&format!("{k}"), p.x - 4.5 * s, p.y + 5.0 * s, 14.0 * s, col);
        }
        let rpm_frac = ((frame.rpm / 9000.0) + self.sweep_phase * 0.35).clamp(0.0, 1.0);
        self.draw_needle(tach_c, tach_r * 0.92, rpm_frac, 135.0, 405.0, s);
        draw_text(
            "RPM x1000",
            tach_c.x - 32.0 * s,
            tach_c.y + tach_r * 0.42,
            13.5 * s,
            Color::from_rgba(210, 202, 188, 235),
        );
        let _ = (rev_cap, PI);

        // High-contrast Oil Pressure & Coolant Temp sub-gauges
        let oil_frac = ((frame.oil_pressure_psi / 100.0) + self.sweep_phase * 0.25).clamp(0.0, 1.0);
        let oil_val = format!("{:.0}", frame.oil_pressure_psi);
        self.draw_sub_gauge(
            oil_c,
            sub_r,
            oil_frac,
            "OIL PSI",
            &oil_val,
            "0",
            "100",
            frame.oil_warning,
            s,
        );

        let water_frac = (((frame.coolant_temp_c - 40.0) / 80.0) + self.sweep_phase * 0.25).clamp(0.0, 1.0);
        let water_val = format!("{:.0}C", frame.coolant_temp_c);
        self.draw_sub_gauge(
            water_c,
            sub_r,
            water_frac,
            "WATER C",
            &water_val,
            "40",
            "120",
            frame.overheat_warning,
            s,
        );

        // Lower digital telemetry boxes
        let box_y = panel_y + panel_h - 68.0 * s;
        let box_h = 50.0 * s;
        let box_w = (panel_w - 120.0 * s) / 3.0;
        for (i, (title, val)) in [
            ("TURBO BOOST", format!("{:+.2} BAR", frame.boost_bar)),
            ("WIDEBAND AFR", format!("{:.1} AFR", frame.afr)),
            (
                "GEAR / SLIP",
                format!(
                    "{}  |  {:.0}%",
                    if frame.gear == 0 {
                        "N".to_string()
                    } else {
                        frame.gear.to_string()
                    },
                    frame.clutch_slip * 100.0
                ),
            ),
        ]
        .iter()
        .enumerate()
        {
            let bx = panel_x + 46.0 * s + (i as f32) * (box_w + 14.0 * s);
            draw_rectangle(bx, box_y, box_w, box_h, Color::from_rgba(14, 15, 19, 245));
            draw_rectangle_lines(bx, box_y, box_w, box_h, 1.6 * s, Color::from_rgba(88, 92, 106, 210));
            draw_text(title, bx + 12.0 * s, box_y + 17.0 * s, 11.5 * s, Color::from_rgba(178, 182, 194, 220));
            draw_text(val, bx + 12.0 * s, box_y + 39.0 * s, 17.0 * s, Color::from_rgba(255, 162, 52, 255));
        }

        let hud = format!(
            "[V] Engine/Cluster   [D] Dyno   [U] Tuning Drawer   [I] Ignition   [W] Throttle   [E/Q] Gear   [M] Audio: {}",
            if audio_muted { "MUTED" } else { "ON" }
        );
                let fcd_status = cfg
            .map(|c| {
                if c.fuel_cut_defender {
                    "FCD: ON"
                } else if frame.boost_bar > 0.60 {
                    "FUEL CUT!"
                } else {
                    "FCD: OFF (0.60b)"
                }
            })
            .unwrap_or("S5 T2");
        let unit_tag = if self.use_mph { "MPH" } else { "KM/H" };
        draw_text(
            &format!("S5 TURBO II  |  {fcd_status}  |  UNIT: {unit_tag} [K]"),
            panel_x + 46.0 * s,
            panel_y + panel_h - 8.0 * s,
            11.0 * s,
            if frame.boost_bar > 0.60 && cfg.map(|c| !c.fuel_cut_defender).unwrap_or(false) {
                Color::from_rgba(255, 86, 48, 255)
            } else {
                Color::from_rgba(175, 178, 190, 215)
            },
        );
        draw_text(&hud, 22.0 * s, h - 14.0 * s, 15.0 * s, Color::from_rgba(185, 185, 192, 255));
    }
}
