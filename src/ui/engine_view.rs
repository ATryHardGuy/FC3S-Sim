use crate::telemetry::{IgnitionState, TelemetryFrame};
use crate::tuning::{BuildConfig, TurboSpec};
use macroquad::prelude::*;
use std::f32::consts::TAU;

pub struct EngineCutawayView {
    rotor_phase: f32,
    turbine_phase: f32,
    fan_phase: f32,
    yaw_offset: f32,
    vib_time: f32,
}

impl EngineCutawayView {
    pub fn new() -> Self {
        Self {
            rotor_phase: 0.0,
            turbine_phase: 0.0,
            fan_phase: 0.0,
            yaw_offset: 0.0,
            vib_time: 0.0,
        }
    }

    pub fn update(&mut self, dt: f32, frame: &TelemetryFrame) {
        let shaft_rps = frame.rpm / 60.0;
        self.rotor_phase = (self.rotor_phase + shaft_rps * TAU * dt) % TAU;

        let boost_pos = frame.boost_bar.max(0.0);
        let turbine_rps = (frame.rpm / 60.0) * 1.4 + boost_pos * 48.0;
        self.turbine_phase = (self.turbine_phase + turbine_rps * TAU * dt) % TAU;

        let fan_rps = if frame.ignition == IgnitionState::Running {
            (frame.rpm / 60.0) * 0.45 + 6.0
        } else {
            0.0
        };
        self.fan_phase = (self.fan_phase + fan_rps * TAU * dt) % TAU;

        let vib_freq = 18.0 + (frame.rpm / 60.0) * 1.2;
        self.vib_time = (self.vib_time + dt * vib_freq) % TAU;

        let (mx, _) = mouse_position();
        let sw = screen_width().max(1.0);
        let target_yaw = (((mx / sw) - 0.5) * 0.24).clamp(-0.14, 0.14);
        self.yaw_offset += (target_yaw - self.yaw_offset) * (6.0 * dt).min(1.0);
    }

    fn iso(&self, origin: Vec2, s: f32, x: f32, y: f32, z: f32) -> Vec2 {
        let ca = self.yaw_offset.cos();
        let sa = self.yaw_offset.sin();
        let rx = x * ca - y * sa;
        let ry = x * sa + y * ca;
        let ix = (rx - ry) * 0.866;
        let iy = (rx + ry) * 0.5 - z;
        origin + vec2(ix * s, iy * s)
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_iso_box(
        &self,
        origin: Vec2,
        s: f32,
        x0: f32,
        y0: f32,
        z0: f32,
        dx: f32,
        dy: f32,
        dz: f32,
        fill: Color,
        stroke: Color,
        thick: f32,
    ) {
        let p000 = self.iso(origin, s, x0, y0, z0);
        let p100 = self.iso(origin, s, x0 + dx, y0, z0);
        let p110 = self.iso(origin, s, x0 + dx, y0 + dy, z0);
        let p010 = self.iso(origin, s, x0, y0 + dy, z0);

        let p001 = self.iso(origin, s, x0, y0, z0 + dz);
        let p101 = self.iso(origin, s, x0 + dx, y0, z0 + dz);
        let p111 = self.iso(origin, s, x0 + dx, y0 + dy, z0 + dz);
        let p011 = self.iso(origin, s, x0, y0 + dy, z0 + dz);

        let top_light = Color::from_rgba(
            (fill.r * 255.0 * 1.25).min(255.0) as u8,
            (fill.g * 255.0 * 1.25).min(255.0) as u8,
            (fill.b * 255.0 * 1.25).min(255.0) as u8,
            245,
        );
        let side_mid = Color::from_rgba(
            (fill.r * 255.0 * 0.78) as u8,
            (fill.g * 255.0 * 0.78) as u8,
            (fill.b * 255.0 * 0.78) as u8,
            245,
        );
        let side_dark = Color::from_rgba(
            (fill.r * 255.0 * 0.50) as u8,
            (fill.g * 255.0 * 0.50) as u8,
            (fill.b * 255.0 * 0.50) as u8,
            245,
        );

        draw_triangle(p001, p101, p111, top_light);
        draw_triangle(p001, p111, p011, top_light);
        draw_triangle(p010, p110, p111, side_mid);
        draw_triangle(p010, p111, p011, side_mid);
        draw_triangle(p100, p110, p111, side_dark);
        draw_triangle(p100, p111, p101, side_dark);

        for (a, b) in [
            (p000, p100),
            (p100, p110),
            (p110, p010),
            (p010, p000),
            (p001, p101),
            (p101, p111),
            (p111, p011),
            (p011, p001),
            (p000, p001),
            (p100, p101),
            (p110, p111),
            (p010, p011),
        ] {
            draw_line(a.x, a.y, b.x, b.y, thick, stroke);
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_iso_ring(
        &self,
        origin: Vec2,
        s: f32,
        x_pos: f32,
        y_center: f32,
        z_center: f32,
        radius: f32,
        segments: usize,
        color: Color,
        thick: f32,
    ) {
        for i in 0..segments {
            let a0 = (i as f32 / segments as f32) * TAU;
            let a1 = ((i + 1) as f32 / segments as f32) * TAU;
            let p0 = self.iso(
                origin,
                s,
                x_pos,
                y_center + a0.cos() * radius,
                z_center + a0.sin() * radius,
            );
            let p1 = self.iso(
                origin,
                s,
                x_pos,
                y_center + a1.cos() * radius,
                z_center + a1.sin() * radius,
            );
            draw_line(p0.x, p0.y, p1.x, p1.y, thick, color);
        }
    }

    /// True two-lobed epitrochoid rotor housing contour with back-wall depth shading
    #[allow(clippy::too_many_arguments)]
    fn draw_epitrochoid_housing(
        &self,
        origin: Vec2,
        s: f32,
        x_pos: f32,
        y_center: f32,
        z_center: f32,
        generating_r: f32,
        eccentricity: f32,
        back_fill: Color,
        front_fill: Color,
        stroke: Color,
        thick: f32,
    ) {
        const STEPS: usize = 64;
        let back_c = self.iso(origin, s, x_pos - 7.0, y_center, z_center);
        let front_c = self.iso(origin, s, x_pos, y_center, z_center);
        let mut back_pts = [Vec2::ZERO; STEPS];
        let mut front_pts = [Vec2::ZERO; STEPS];

        for i in 0..STEPS {
            let theta = (i as f32 / STEPS as f32) * TAU;
            let lobe_y = y_center + (generating_r * theta.cos() + eccentricity * (2.0 * theta).cos());
            let lobe_z = z_center + (generating_r * 0.82 * theta.sin() + eccentricity * 0.82 * (2.0 * theta).sin());
            back_pts[i] = self.iso(origin, s, x_pos - 7.0, lobe_y, lobe_z);
            front_pts[i] = self.iso(origin, s, x_pos, lobe_y, lobe_z);
        }

        // Darker rear chamber wall for depth
        for i in 0..STEPS {
            let next = back_pts[(i + 1) % STEPS];
            draw_triangle(back_c, back_pts[i], next, back_fill);
        }
        // Translucent front cutaway rim
        for i in 0..STEPS {
            let next = front_pts[(i + 1) % STEPS];
            draw_triangle(front_c, front_pts[i], next, front_fill);
            draw_line(front_pts[i].x, front_pts[i].y, next.x, next.y, thick, stroke);
        }
    }

    /// Convex-sided triangular rotary piston orbiting on the eccentric shaft (1:3 ratio)
    #[allow(clippy::too_many_arguments)]
    fn draw_rotary_piston(
        &self,
        origin: Vec2,
        s: f32,
        x_pos: f32,
        y_center: f32,
        z_center: f32,
        phase: f32,
        radius: f32,
        fill: Color,
        stroke: Color,
        thick: f32,
    ) {
        let orbit_y = phase.cos() * (radius * 0.22);
        let orbit_z = phase.sin() * (radius * 0.16);
        let spin = phase / 3.0;

        const SEGMENTS: usize = 24;
        let center_2d = self.iso(origin, s, x_pos, y_center + orbit_y, z_center + orbit_z);
        let mut pts = [Vec2::ZERO; SEGMENTS];
        for i in 0..SEGMENTS {
            let a = spin + (i as f32 / SEGMENTS as f32) * TAU;
            let lobe = 1.0 + 0.14 * (3.0 * (a - spin)).cos();
            let ry = y_center + orbit_y + a.cos() * radius * lobe;
            let rz = z_center + orbit_z + a.sin() * radius * 0.84 * lobe;
            pts[i] = self.iso(origin, s, x_pos, ry, rz);
        }

        for i in 0..SEGMENTS {
            let next = pts[(i + 1) % SEGMENTS];
            draw_triangle(center_2d, pts[i], next, fill);
        }
        for i in 0..SEGMENTS {
            let next = pts[(i + 1) % SEGMENTS];
            draw_line(pts[i].x, pts[i].y, next.x, next.y, thick, stroke);
        }

        // Eccentric hub ring
        draw_circle(center_2d.x, center_2d.y, 4.5 * s, stroke);

        // Apex seals
        for k in 0..3 {
            let apex_a = spin + (k as f32) * (TAU / 3.0);
            let ay = y_center + orbit_y + apex_a.cos() * radius * 1.14;
            let az = z_center + orbit_z + apex_a.sin() * radius * 0.84 * 1.14;
            let ap = self.iso(origin, s, x_pos, ay, az);
            draw_circle(ap.x, ap.y, 3.4 * s, Color::from_rgba(255, 92, 28, 255));
        }
    }

    /// Spiral snail-shell turbo compressor/turbine volute
    #[allow(clippy::too_many_arguments)]
    fn draw_snail_volute(
        &self,
        origin: Vec2,
        s: f32,
        x_pos: f32,
        y_center: f32,
        z_center: f32,
        base_r: f32,
        scroll_gain: f32,
        wheel_phase: f32,
        accent: Color,
        line_col: Color,
    ) {
        const VOLUTE_STEPS: usize = 36;
        let hub = self.iso(origin, s, x_pos, y_center, z_center);
        let shadow_hub = self.iso(origin, s, x_pos - 6.0, y_center - 4.0, z_center - 4.0);
        let mut outer_pts = [Vec2::ZERO; VOLUTE_STEPS];
        let mut shadow_pts = [Vec2::ZERO; VOLUTE_STEPS];

        for i in 0..VOLUTE_STEPS {
            let frac = i as f32 / VOLUTE_STEPS as f32;
            let ang = frac * TAU;
            let r = base_r * (0.72 + frac * scroll_gain);
            let py = y_center + ang.cos() * r;
            let pz = z_center + ang.sin() * r * 0.86;
            outer_pts[i] = self.iso(origin, s, x_pos, py, pz);
            shadow_pts[i] = self.iso(origin, s, x_pos - 6.0, py - 4.0, pz - 4.0);
        }

        for i in 0..VOLUTE_STEPS {
            let next = outer_pts[(i + 1) % VOLUTE_STEPS];
            let s_next = shadow_pts[(i + 1) % VOLUTE_STEPS];
            draw_triangle(shadow_hub, shadow_pts[i], s_next, Color::from_rgba(24, 26, 32, 235));
            draw_triangle(hub, outer_pts[i], next, Color::from_rgba(52, 55, 66, 232));
        }
        for i in 0..VOLUTE_STEPS {
            let next = outer_pts[(i + 1) % VOLUTE_STEPS];
            draw_line(outer_pts[i].x, outer_pts[i].y, next.x, next.y, 2.3 * s, accent);
        }

        let wr = base_r * 0.68;
        for b in 0..8 {
            let ang = wheel_phase + (b as f32 / 8.0) * TAU;
            let tip = self.iso(
                origin,
                s,
                x_pos + 1.5,
                y_center + ang.cos() * wr,
                z_center + ang.sin() * wr * 0.84,
            );
            draw_line(hub.x, hub.y, tip.x, tip.y, 1.9 * s, line_col);
        }
        draw_circle(hub.x, hub.y, 4.4 * s, accent);
    }

    pub fn draw(&self, frame: &TelemetryFrame, cfg: Option<&BuildConfig>, audio_muted: bool) {
        let w = screen_width();
        let h = screen_height();
        let s = (w / 1280.0).min(h / 720.0);

        clear_background(Color::from_rgba(13, 14, 17, 255));

        let grid_step = 32.0 * s;
        let mut gx = 0.0;
        while gx < w {
            draw_line(gx, 0.0, gx, h, 1.0, Color::from_rgba(23, 25, 30, 255));
            gx += grid_step;
        }
        let mut gy = 0.0;
        while gy < h {
            draw_line(0.0, gy, w, gy, 1.0, Color::from_rgba(23, 25, 30, 255));
            gy += grid_step;
        }

        let vib_amp = if frame.ignition == IgnitionState::Running {
            (0.45 + (frame.rpm / 9000.0) * 1.15) * s
        } else {
            0.0
        };
        let jitter = vec2(
            self.vib_time.cos() * vib_amp,
            self.vib_time.sin() * vib_amp * 0.7,
        );
        let origin = vec2(w * 0.52, h * 0.54) + jitter;

        let line_col = Color::from_rgba(238, 228, 208, 240);
        let sub_col = Color::from_rgba(170, 162, 148, 215);
        let iron_fill = Color::from_rgba(44, 46, 54, 245);
        let accent_amber = Color::from_rgba(255, 148, 38, 255);
        let flame_core = Color::from_rgba(255, 220, 95, 255);
        let flame_outer = Color::from_rgba(255, 72, 24, 235);

        // 1. Subframe & Engine Mount Crossmembers (drawn first for depth)
        self.draw_iso_box(
            origin,
            s,
            -162.0,
            -78.0,
            -56.0,
            22.0,
            156.0,
            12.0,
            Color::from_rgba(20, 22, 27, 225),
            Color::from_rgba(125, 120, 110, 175),
            1.3 * s,
        );
        self.draw_iso_box(
            origin,
            s,
            96.0,
            -78.0,
            -56.0,
            22.0,
            156.0,
            12.0,
            Color::from_rgba(20, 22, 27, 225),
            Color::from_rgba(125, 120, 110, 175),
            1.3 * s,
        );

        // 2. Front, Center & Rear Irons + Eccentric Shaft / Front Pulley
        for ix in [-106.0, -48.0, 10.0] {
            self.draw_iso_box(
                origin,
                s,
                ix,
                -52.0,
                -34.0,
                10.0,
                104.0,
                84.0,
                iron_fill,
                sub_col,
                1.6 * s,
            );
            self.draw_iso_ring(origin, s, ix + 5.0, 0.0, 10.0, 42.0, 28, sub_col, 1.3 * s);
        }
        self.draw_iso_ring(origin, s, 26.0, 0.0, 10.0, 34.0, 24, accent_amber, 2.2 * s);
        self.draw_iso_ring(origin, s, 32.0, 0.0, 10.0, 22.0, 20, line_col, 1.6 * s);

        // 3. True Epitrochoid Rotor Housings + Orbiting Triangular Rotors
        for (idx, hx) in [-77.0_f32, -19.0_f32].iter().enumerate() {
            self.draw_epitrochoid_housing(
                origin,
                s,
                *hx,
                0.0,
                10.0,
                38.0,
                9.5,
                Color::from_rgba(24, 26, 32, 235),
                Color::from_rgba(58, 62, 74, 165),
                line_col,
                2.1 * s,
            );
            let phase_shift = if idx == 0 {
                0.0
            } else {
                std::f32::consts::PI * 0.66
            };
            self.draw_rotary_piston(
                origin,
                s,
                *hx + 1.5,
                0.0,
                10.0,
                self.rotor_phase + phase_shift,
                26.0,
                Color::from_rgba(255, 142, 36, 125),
                accent_amber,
                2.3 * s,
            );
        }

        if frame.combustion_intensity > 0.03 {
            let comb_c = self.iso(origin, s, -18.0, 12.0, 18.0);
            let alpha = (frame.combustion_intensity * 165.0).clamp(0.0, 180.0) as u8;
            draw_circle(
                comb_c.x,
                comb_c.y,
                (11.0 + frame.combustion_intensity * 11.0) * s,
                Color::from_rgba(255, 95, 24, alpha),
            );
        }

        // 4. Intake Manifold: 4 Curved Runners -> Contoured Plenum -> Throttle Body
        for rx in [-84.0, -62.0, -40.0, -18.0] {
            let p_port = self.iso(origin, s, rx, -36.0, 26.0);
            let p_mid = self.iso(origin, s, rx, -54.0, 48.0);
            let p_top = self.iso(origin, s, rx, -26.0, 62.0);
            draw_line(p_port.x, p_port.y, p_mid.x, p_mid.y, 5.5 * s, sub_col);
            draw_line(p_mid.x, p_mid.y, p_top.x, p_top.y, 5.5 * s, line_col);
        }
        self.draw_iso_box(
            origin,
            s,
            -94.0,
            -34.0,
            54.0,
            118.0,
            68.0,
            24.0,
            Color::from_rgba(68, 72, 84, 245),
            line_col,
            2.0 * s,
        );
        for rib in 0..4 {
            let rx = -78.0 + (rib as f32) * 28.0;
            self.draw_iso_box(
                origin,
                s,
                rx,
                -36.0,
                78.0,
                8.0,
                72.0,
                6.0,
                Color::from_rgba(92, 96, 110, 245),
                line_col,
                1.5 * s,
            );
        }
        self.draw_iso_box(
            origin,
            s,
            24.0,
            -18.0,
            58.0,
            28.0,
            36.0,
            18.0,
            iron_fill,
            accent_amber,
            1.8 * s,
        );

        // 5. Tubular Exhaust Header, Collector, Downpipe & Decel Flame Flash
        let exh_1 = self.iso(origin, s, -72.0, 34.0, 2.0);
        let exh_2 = self.iso(origin, s, -16.0, 34.0, 2.0);
        let collector = self.iso(origin, s, -36.0, 74.0, 10.0);
        let downpipe_mid = self.iso(origin, s, -78.0, 92.0, -22.0);
        let downpipe_tip = self.iso(origin, s, -116.0, 98.0, -48.0);

        draw_line(exh_1.x, exh_1.y, collector.x, collector.y, 6.5 * s, accent_amber);
        draw_line(exh_2.x, exh_2.y, collector.x, collector.y, 6.5 * s, accent_amber);
        draw_line(collector.x, collector.y, downpipe_mid.x, downpipe_mid.y, 7.5 * s, line_col);
        draw_line(downpipe_mid.x, downpipe_mid.y, downpipe_tip.x, downpipe_tip.y, 7.5 * s, sub_col);

        let flame_strength =
            (frame.exhaust_pop * 1.15 + if frame.rev_limit_cut { 0.55 } else { 0.0 }).clamp(0.0, 1.2);
        if flame_strength > 0.04 {
            let glow_r = (14.0 + flame_strength * 24.0) * s;
            let outer_a = (flame_strength * 145.0).clamp(0.0, 175.0) as u8;
            let inner_a = (flame_strength * 220.0).clamp(0.0, 245.0) as u8;
            draw_circle(
                collector.x,
                collector.y,
                glow_r,
                Color::from_rgba(flame_outer.r as u8, flame_outer.g as u8, flame_outer.b as u8, outer_a),
            );
            draw_circle(
                collector.x,
                collector.y,
                glow_r * 0.48,
                Color::from_rgba(flame_core.r as u8, flame_core.g as u8, flame_core.b as u8, inner_a),
            );
            if flame_strength > 0.45 {
                draw_circle(
                    downpipe_tip.x,
                    downpipe_tip.y,
                    glow_r * 0.72,
                    Color::from_rgba(flame_outer.r as u8, flame_outer.g as u8, flame_outer.b as u8, outer_a),
                );
            }
        }

        // 6. Snail-Shell Turbocharger Volute + Spinning Impeller
        let turbo_large = cfg.map(|c| matches!(c.turbo, TurboSpec::SingleLargeTurbo)).unwrap_or(false);
        let volute_r = if turbo_large { 34.0 } else { 27.0 };
        self.draw_snail_volute(
            origin,
            s,
            -36.0,
            78.0,
            16.0,
            volute_r,
            0.55,
            self.turbine_phase,
            accent_amber,
            line_col,
        );

        // 7. Front Radiator/Intercooler Core, Cooling Fan & Upper Crossover Plumbing
        self.draw_iso_box(
            origin,
            s,
            120.0,
            -80.0,
            -44.0,
            20.0,
            160.0,
            120.0,
            Color::from_rgba(34, 36, 42, 245),
            line_col,
            2.0 * s,
        );
        for fin in 1..=6 {
            let fz = -38.0 + (fin as f32) * 16.0;
            let a = self.iso(origin, s, 140.0, -74.0, fz);
            let b = self.iso(origin, s, 140.0, 74.0, fz);
            draw_line(a.x, a.y, b.x, b.y, 1.2 * s, sub_col);
        }

        let pipe_start = self.iso(origin, s, 52.0, 0.0, 66.0);
        let pipe_mid = self.iso(origin, s, 88.0, 8.0, 74.0);
        let pipe_end = self.iso(origin, s, 128.0, 0.0, 56.0);
        draw_line(pipe_start.x, pipe_start.y, pipe_mid.x, pipe_mid.y, 8.0 * s, line_col);
        draw_line(pipe_mid.x, pipe_mid.y, pipe_end.x, pipe_end.y, 8.0 * s, line_col);

        let fan_c = self.iso(origin, s, 108.0, 0.0, 16.0);
        let fr = 44.0 * s;
        for b in 0..8 {
            let ang = self.fan_phase + (b as f32 / 8.0) * TAU;
            let tip = fan_c + vec2(ang.cos() * fr * 0.85, ang.sin() * fr * 0.72);
            draw_line(fan_c.x, fan_c.y, tip.x, tip.y, 2.2 * s, sub_col);
        }

        // Top-left telemetry card
        let card_w = 660.0 * s;
        let card_h = 78.0 * s;
        draw_rectangle(18.0 * s, 16.0 * s, card_w, card_h, Color::from_rgba(18, 20, 26, 242));
        draw_rectangle_lines(18.0 * s, 16.0 * s, card_w, card_h, 2.0 * s, accent_amber);
        draw_text(
            "13B-T EPITROCHOID ROTARY ASSEMBLY + SNAIL TURBO   [V] CLUSTER   [D] DYNO",
            28.0 * s,
            37.0 * s,
            14.0 * s,
            accent_amber,
        );
        let pop_tag = if frame.exhaust_pop > 0.15 { "POP/FLAME" } else { "STEADY" };
        let te = format!(
            "RPM {:4.0}  |  BOOST {:+4.2} BAR  |  AFR {:4.1}  |  H2O {:3.0} C  |  OIL {:3.0} PSI  |  EXH {}",
            frame.rpm, frame.boost_bar, frame.afr, frame.coolant_temp_c, frame.oil_pressure_psi, pop_tag
        );
        draw_text(&te, 28.0 * s, 57.0 * s, 13.0 * s, Color::from_rgba(245, 242, 235, 255));
        let spec_str = if let Some(c) = cfg {
            format!(
                "BUILD: {}  |  {}  |  EXH/BOV: {}  |  FW: {}",
                c.turbo.label(),
                c.port.label(),
                if c.free_flow_exhaust_and_bov { "ON" } else { "OFF" },
                if c.lightweight_flywheel { "LIGHT" } else { "STD" }
            )
        } else {
            "BUILD: EXTERNAL TELEMETRY".to_string()
        };
        draw_text(&spec_str, 28.0 * s, 75.0 * s, 12.5 * s, Color::from_rgba(195, 210, 225, 245));

        let hud = format!(
            "[V] Cluster   [D] Dyno   [U] Tuning Drawer   [I] Ignition   [W] Throttle   [E/Q] Gear   [M] Audio: {}",
            if audio_muted { "MUTED" } else { "ON" }
        );
        draw_text(&hud, 22.0 * s, h - 14.0 * s, 15.0 * s, Color::from_rgba(185, 185, 192, 255));
    }
}
