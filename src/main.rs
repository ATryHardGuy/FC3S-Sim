mod audio;
mod sim;
mod telemetry;
mod tuning;
mod ui;

use audio::{AudioEngine, EngineAudioState};
use macroquad::prelude::*;
use sim::rotary::RotaryEngine;
use telemetry::{ControlInput, IgnitionState, SerialObdStubSource, TelemetrySource};
use ui::cluster::ClusterUI;
use ui::dyno_view::DynoView;
use ui::effects::ClusterEffects;
use ui::engine_view::EngineCutawayView;
use ui::tuning_panel::TuningPanelUI;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ViewMode {
    Cluster,
    EngineIso,
    Dyno,
}

fn window_conf() -> Conf {
    Conf {
        window_title: "FC3S-Sim | 1989 Mazda RX-7 13B-T".to_owned(),
        window_width: 1280,
        window_height: 720,
        high_dpi: true,
        window_resizable: true,
        ..Default::default()
    }
}

#[macroquad::main(window_conf)]
async fn main() {
    let mut sources: Vec<Box<dyn TelemetrySource>> = vec![
        Box::new(RotaryEngine::new()),
        Box::new(SerialObdStubSource::new()),
    ];
    let mut active_source_idx = 0usize;

    let mut cluster = ClusterUI::new();
    let mut engine_view = EngineCutawayView::new();
    let mut dyno_view = DynoView::new();
    let mut effects = ClusterEffects::new();
    let audio_state = EngineAudioState::new();
    let _audio_engine = AudioEngine::start(audio_state.clone());

    let mut view_mode = ViewMode::Cluster;
    let mut show_tuning_panel = false;

    let fixed_dt = 1.0 / 120.0;
    let mut accumulator = 0.0;
    let mut latest_frame = sources[active_source_idx].step(0.0, ControlInput::default());

    loop {
        let dt = get_frame_time().min(0.05);
        accumulator += dt;

        if is_key_pressed(KeyCode::T) {
            active_source_idx = (active_source_idx + 1) % sources.len();
            accumulator = 0.0;
        }
        if is_key_pressed(KeyCode::V) {
            view_mode = match view_mode {
                ViewMode::EngineIso => ViewMode::Cluster,
                _ => ViewMode::EngineIso,
            };
        }
        if is_key_pressed(KeyCode::D) {
            view_mode = match view_mode {
                ViewMode::Dyno => ViewMode::Cluster,
                _ => ViewMode::Dyno,
            };
        }
        if view_mode == ViewMode::Dyno {
            if is_key_pressed(KeyCode::C) {
                dyno_view.start_or_reset_pull(sources[active_source_idx].build_config(), latest_frame.gear);
            }
            if is_key_pressed(KeyCode::X) {
                dyno_view.clear_pulls();
            }
        }
        if is_key_pressed(KeyCode::U) {
            show_tuning_panel = !show_tuning_panel;
        }
        if is_key_pressed(KeyCode::I) {
            sources[active_source_idx].toggle_ignition();
        }
        if is_key_pressed(KeyCode::E) || is_key_pressed(KeyCode::Up) {
            sources[active_source_idx].shift_up();
        }
        if is_key_pressed(KeyCode::Q) || is_key_pressed(KeyCode::Down) {
            sources[active_source_idx].shift_down();
        }
        if is_key_pressed(KeyCode::K) {
            cluster.use_mph = !cluster.use_mph;
        }
        if is_key_pressed(KeyCode::M) {
            audio_state.toggle_mute();
        }

        if let Some(cfg) = sources[active_source_idx].build_config_mut() {
            TuningPanelUI::handle_keys(cfg);
        }

        let input = ControlInput {
            throttle: if is_key_down(KeyCode::W) { 1.0 } else { 0.0 },
            brake: if is_key_down(KeyCode::S) { 1.0 } else { 0.0 },
            clutch: if is_key_down(KeyCode::Space) { 1.0 } else { 0.0 },
        };

        while accumulator >= fixed_dt {
            latest_frame = sources[active_source_idx].step(fixed_dt, input);
            dyno_view.record_frame(&latest_frame);
            accumulator -= fixed_dt;
        }

        let sweep = sources[active_source_idx].sweep_factor();
        let _source_name = sources[active_source_idx].source_name();
        let cfg_opt = sources[active_source_idx].build_config().copied();

        audio_state.update(&latest_frame);
        cluster.update(dt, &latest_frame, sweep);
        engine_view.update(dt, &latest_frame);

        effects.begin_scene();
        match view_mode {
            ViewMode::Cluster => cluster.draw(&latest_frame, cfg_opt.as_ref(), audio_state.is_muted()),
            ViewMode::EngineIso => engine_view.draw(&latest_frame, cfg_opt.as_ref(), audio_state.is_muted()),
            ViewMode::Dyno => dyno_view.draw(&latest_frame, cfg_opt.as_ref(), audio_state.is_muted()),
        }

        if show_tuning_panel {
            if let Some(cfg) = cfg_opt {
                TuningPanelUI::draw(&cfg);
            }
        }

        let amber_strength = if latest_frame.ignition == IgnitionState::Off {
            0.15
        } else {
            1.0
        };
        effects.end_scene_and_composite(amber_strength);

        next_frame().await;
    }
}
