use crate::tuning::BuildConfig;
use macroquad::prelude::*;

pub struct TuningPanelUI;

impl TuningPanelUI {
    pub fn handle_keys(cfg: &mut BuildConfig) {
        if is_key_pressed(KeyCode::Key1) {
            cfg.apply_preset_stock();
        }
        if is_key_pressed(KeyCode::Key2) {
            cfg.apply_preset_street_build();
        }
        if is_key_pressed(KeyCode::Key3) {
            cfg.apply_preset_big_single();
        }
        if is_key_pressed(KeyCode::B) {
            cfg.turbo = cfg.turbo.toggle();
            cfg.wastegate_boost_bar = cfg.wastegate_boost_bar.min(cfg.max_boost_bar());
        }
        if is_key_pressed(KeyCode::P) {
            cfg.port = cfg.port.next();
        }
        if is_key_pressed(KeyCode::X) {
            cfg.free_flow_exhaust_and_bov = !cfg.free_flow_exhaust_and_bov;
        }
        if is_key_pressed(KeyCode::F) {
            cfg.lightweight_flywheel = !cfg.lightweight_flywheel;
        }

        let boost_step = if is_key_down(KeyCode::LeftShift) || is_key_down(KeyCode::RightShift) {
            0.05
        } else {
            0.01
        };
        if is_key_pressed(KeyCode::RightBracket) || (is_key_down(KeyCode::RightBracket) && is_key_down(KeyCode::LeftShift)) {
            cfg.wastegate_boost_bar = (cfg.wastegate_boost_bar + boost_step).clamp(0.15, 1.45);
        }
        if is_key_pressed(KeyCode::LeftBracket) || (is_key_down(KeyCode::LeftBracket) && is_key_down(KeyCode::LeftShift)) {
            cfg.wastegate_boost_bar = (cfg.wastegate_boost_bar - boost_step).clamp(0.15, 1.45);
        }

        if is_key_pressed(KeyCode::Period) {
            cfg.target_boost_afr = (cfg.target_boost_afr + 0.1).clamp(9.8, 13.5);
        }
        if is_key_pressed(KeyCode::Comma) {
            cfg.target_boost_afr = (cfg.target_boost_afr - 0.1).clamp(9.8, 13.5);
        }

        if is_key_pressed(KeyCode::Equal) {
            cfg.idle_rpm = (cfg.idle_rpm + 50.0).clamp(700.0, 1600.0);
        }
        if is_key_pressed(KeyCode::Minus) {
            cfg.idle_rpm = (cfg.idle_rpm - 50.0).clamp(700.0, 1600.0);
        }

        if is_key_pressed(KeyCode::L) {
            cfg.port_lope_amount = if cfg.port_lope_amount >= 2.2 {
                0.5
            } else {
                cfg.port_lope_amount + 0.35
            };
        }

        if is_key_pressed(KeyCode::R) {
            cfg.rev_limit_rpm = if cfg.rev_limit_rpm >= 9200.0 {
                7800.0
            } else {
                cfg.rev_limit_rpm + 200.0
            };
        }
    }

    /// Docked bottom drawer so gauges and warning lamps are never obstructed.
    pub fn draw(cfg: &BuildConfig) {
        let w = screen_width();
        let h = screen_height();
        let scale = (w / 1280.0).min(h / 720.0);

        let pw = w - 44.0 * scale;
        let ph = 86.0 * scale;
        let px = 22.0 * scale;
        let py = h - ph - 34.0 * scale;

        draw_rectangle(px, py, pw, ph, Color::from_rgba(14, 15, 19, 240));
        draw_rectangle_lines(px, py, pw, ph, 1.8 * scale, Color::from_rgba(255, 145, 38, 195));

        draw_text(
            "ECU TUNING & BOLT-ON DRAWER [U]   |   Presets: [1] Stock S5   [2] Street Port   [3] Big Single",
            px + 12.0 * scale,
            py + 18.0 * scale,
            13.0 * scale,
            Color::from_rgba(255, 165, 55, 255),
        );

        let r1 = py + 42.0 * scale;
        let r2 = py + 66.0 * scale;

        draw_text(
            &format!("[B] Turbo: {}", cfg.turbo.label()),
            px + 12.0 * scale,
            r1,
            13.0 * scale,
            Color::from_rgba(245, 195, 120, 245),
        );
        draw_text(
            &format!("[P] Port: {}", cfg.port.label()),
            px + 250.0 * scale,
            r1,
            13.0 * scale,
            Color::from_rgba(245, 195, 120, 245),
        );
        draw_text(
            &format!(
                "[X] Exhaust/BOV: {}   [F] Flywheel: {}",
                if cfg.free_flow_exhaust_and_bov { "ON" } else { "OFF" },
                if cfg.lightweight_flywheel { "LIGHT" } else { "STOCK" }
            ),
            px + 470.0 * scale,
            r1,
            13.0 * scale,
            Color::from_rgba(175, 225, 185, 245),
        );

        draw_text(
            &format!("[[ / ]] Boost: {:+.2} bar (Cap {:+.2})", cfg.wastegate_boost_bar, cfg.max_boost_bar()),
            px + 12.0 * scale,
            r2,
            13.0 * scale,
            Color::from_rgba(255, 145, 65, 245),
        );
        draw_text(
            &format!("[, / .] AFR: {:.1}", cfg.target_boost_afr),
            px + 315.0 * scale,
            r2,
            13.0 * scale,
            Color::from_rgba(245, 185, 90, 245),
        );
        draw_text(
            &format!("[- / =] Idle: {:.0} RPM   [L] Lope: {:.2}x", cfg.idle_rpm, cfg.port_lope_amount),
            px + 470.0 * scale,
            r2,
            13.0 * scale,
            Color::from_rgba(220, 200, 175, 245),
        );
        draw_text(
            &format!("[R] Rev Cut: {:.0} RPM", cfg.rev_limit_rpm),
            px + 810.0 * scale,
            r2,
            13.0 * scale,
            Color::from_rgba(255, 95, 65, 245),
        );
    }
}
