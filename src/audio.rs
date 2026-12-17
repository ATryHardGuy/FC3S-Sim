use crate::telemetry::{IgnitionState, TelemetryFrame};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc, Mutex,
};

#[derive(Debug, Clone, Copy, Default)]
struct AudioParams {
    running: bool,
    rpm: f32,
    throttle: f32,
    boost_bar: f32,
    bov_vent: f32,
    exhaust_pop: f32,
    redline_buzzer: bool,
}

#[derive(Clone)]
pub struct EngineAudioState {
    params: Arc<Mutex<AudioParams>>,
    muted: Arc<AtomicBool>,
}

impl EngineAudioState {
    pub fn new() -> Self {
        Self {
            params: Arc::new(Mutex::new(AudioParams::default())),
            muted: Arc::new(AtomicBool::new(false)),
        }
    }

    pub fn update(&self, frame: &TelemetryFrame) {
        if let Ok(mut guard) = self.params.lock() {
            guard.running = matches!(frame.ignition, IgnitionState::Running | IgnitionState::Cranking);
            guard.rpm = frame.rpm;
            guard.throttle = frame.throttle;
            guard.boost_bar = frame.boost_bar;
            guard.bov_vent = frame.bov_vent;
            guard.exhaust_pop = frame.exhaust_pop;
            guard.redline_buzzer = frame.redline_buzzer;
        }
    }

    pub fn toggle_mute(&self) {
        let prev = self.muted.load(Ordering::Relaxed);
        self.muted.store(!prev, Ordering::Relaxed);
    }

    pub fn is_muted(&self) -> bool {
        self.muted.load(Ordering::Relaxed)
    }
}

pub struct AudioEngine {
    _stream: Option<cpal::Stream>,
}

impl AudioEngine {
    pub fn start(state: EngineAudioState) -> Self {
        let stream = Self::init_stream(state);
        Self { _stream: stream }
    }

    fn init_stream(state: EngineAudioState) -> Option<cpal::Stream> {
        let host = cpal::default_host();
        let device = host.default_output_device()?;
        let supported = device.default_output_config().ok()?;
        let sample_rate = supported.sample_rate().0 as f32;
        let channels = supported.channels() as usize;

        let mut pulse_phase: f32 = 0.0;
        let mut sub_phase: f32 = 0.0;
        let mut turbo_phase: f32 = 0.0;
        let mut buzzer_phase: f32 = 0.0;
        let mut pop_phase: f32 = 0.0;
        let mut last_pop_env: f32 = 0.0;
        let mut lp_state: f32 = 0.0;
        let mut lp_sub_state: f32 = 0.0;
        let mut noise_seed: u32 = 0x13B7_A94D;

        let err_fn = |err| eprintln!("Audio stream error: {err}");

        let stream = match supported.sample_format() {
            cpal::SampleFormat::F32 => device.build_output_stream(
                &supported.into(),
                move |data: &mut [f32], _| {
                    let muted = state.is_muted();
                    let p = state.params.lock().map(|g| *g).unwrap_or_default();
                    for frame_samples in data.chunks_mut(channels.max(1)) {
                        let s = if muted || !p.running {
                            0.0
                        } else {
                            next_sample(
                                sample_rate,
                                p,
                                &mut pulse_phase,
                                &mut sub_phase,
                                &mut turbo_phase,
                                &mut buzzer_phase,
                                &mut pop_phase,
                                &mut last_pop_env,
                                &mut lp_state,
                                &mut lp_sub_state,
                                &mut noise_seed,
                            )
                        };
                        for sample in frame_samples.iter_mut() {
                            *sample = s;
                        }
                    }
                },
                err_fn,
                None,
            ),
            cpal::SampleFormat::I16 => device.build_output_stream(
                &supported.into(),
                move |data: &mut [i16], _| {
                    let muted = state.is_muted();
                    let p = state.params.lock().map(|g| *g).unwrap_or_default();
                    for frame_samples in data.chunks_mut(channels.max(1)) {
                        let s = if muted || !p.running {
                            0.0
                        } else {
                            next_sample(
                                sample_rate,
                                p,
                                &mut pulse_phase,
                                &mut sub_phase,
                                &mut turbo_phase,
                                &mut buzzer_phase,
                                &mut pop_phase,
                                &mut last_pop_env,
                                &mut lp_state,
                                &mut lp_sub_state,
                                &mut noise_seed,
                            )
                        };
                        let scaled = (s.clamp(-1.0, 1.0) * i16::MAX as f32) as i16;
                        for sample in frame_samples.iter_mut() {
                            *sample = scaled;
                        }
                    }
                },
                err_fn,
                None,
            ),
            cpal::SampleFormat::U16 => device.build_output_stream(
                &supported.into(),
                move |data: &mut [u16], _| {
                    let muted = state.is_muted();
                    let p = state.params.lock().map(|g| *g).unwrap_or_default();
                    for frame_samples in data.chunks_mut(channels.max(1)) {
                        let s = if muted || !p.running {
                            0.0
                        } else {
                            next_sample(
                                sample_rate,
                                p,
                                &mut pulse_phase,
                                &mut sub_phase,
                                &mut turbo_phase,
                                &mut buzzer_phase,
                                &mut pop_phase,
                                &mut last_pop_env,
                                &mut lp_state,
                                &mut lp_sub_state,
                                &mut noise_seed,
                            )
                        };
                        let norm = (s.clamp(-1.0, 1.0) * 0.5 + 0.5) * u16::MAX as f32;
                        for sample in frame_samples.iter_mut() {
                            *sample = norm as u16;
                        }
                    }
                },
                err_fn,
                None,
            ),
            _ => return None,
        }
        .ok()?;

        stream.play().ok()?;
        Some(stream)
    }
}

#[allow(clippy::too_many_arguments)]
fn next_sample(
    sample_rate: f32,
    p: AudioParams,
    pulse_phase: &mut f32,
    sub_phase: &mut f32,
    turbo_phase: &mut f32,
    buzzer_phase: &mut f32,
    pop_phase: &mut f32,
    last_pop_env: &mut f32,
    lp_state: &mut f32,
    lp_sub_state: &mut f32,
    noise_seed: &mut u32,
) -> f32 {
    let tau = std::f32::consts::TAU;
    let rpm_norm = (p.rpm / 9000.0).clamp(0.0, 1.2);

    // Deep rotary exhaust pulse frequency (kept warm & chesty, not high-pitched)
    let pulse_hz = (28.0 + (p.rpm / 60.0) * 1.45).clamp(24.0, 220.0);
    *pulse_phase = (*pulse_phase + pulse_hz / sample_rate) % 1.0;

    // Sub-bass chop one octave below for the rhythmic rotary throb
    let sub_hz = (pulse_hz * 0.5).clamp(14.0, 110.0);
    *sub_phase = (*sub_phase + sub_hz / sample_rate) % 1.0;

    // Shaped exhaust pulse: sharp-ish pressure wave softened by low-pass filtering
    let shaped_pulse = (*pulse_phase * tau).sin() * 0.65 + ((*pulse_phase * 2.0) * tau).sin() * 0.25;
    let sub_chop = (*sub_phase * tau).sin();

    // Warm low-pass cutoff opens slightly with throttle and RPM, but stays deep
    let cutoff_hz = (210.0 + rpm_norm * 480.0 + p.throttle * 260.0).clamp(180.0, 980.0);
    let alpha = (tau * cutoff_hz / sample_rate).clamp(0.005, 0.35);
    *lp_state += alpha * (shaped_pulse - *lp_state);

    let sub_alpha = (tau * 135.0 / sample_rate).clamp(0.003, 0.15);
    *lp_sub_state += sub_alpha * (sub_chop - *lp_sub_state);

    let exhaust_body = *lp_state * 0.72 + *lp_sub_state * 0.58;
    let body_gain = (0.24 + p.throttle * 0.18 + rpm_norm * 0.08).clamp(0.20, 0.50);

    // Subtle, low-level turbo air / spool tone (never piercing)
    let boost_pos = p.boost_bar.max(0.0);
    let turbo_hz = (680.0 + rpm_norm * 1150.0 + boost_pos * 550.0).min(2400.0);
    *turbo_phase = (*turbo_phase + turbo_hz / sample_rate) % 1.0;
    let turbo_amp = (boost_pos * 0.015 + p.bov_vent * 0.025).clamp(0.0, 0.045);
    let turbo_tone = (*turbo_phase * tau).sin() * turbo_amp;

    // Deep decel exhaust pop / backfire thump
    let mut pop_sample = 0.0;
    if p.exhaust_pop > 0.01 {
        *noise_seed = noise_seed.wrapping_mul(1664525).wrapping_add(1013904223);
        let white = ((*noise_seed >> 8) as f32 / (0x00FF_FFFF as f32)) * 2.0 - 1.0;
        let pop_hz = (52.0 + p.exhaust_pop * 32.0).clamp(45.0, 95.0);
        *pop_phase = (*pop_phase + pop_hz / sample_rate) % 1.0;
        let thump = (*pop_phase * tau).sin() * 0.82 + white * 0.18;
        let env = p.exhaust_pop.powf(1.4);
        *last_pop_env = env;
        pop_sample = thump * env * 0.32;
    } else if *last_pop_env > 0.001 {
        *last_pop_env *= 0.993;
        pop_sample = (*pop_phase * tau).sin() * (*last_pop_env) * 0.18;
    }

    // Gentle, low-volume redline buzzer near top RPM
    let buzzer = if p.redline_buzzer {
        *buzzer_phase = (*buzzer_phase + 1150.0 / sample_rate) % 1.0;
        let sq = if *buzzer_phase < 0.5 { 1.0 } else { -1.0 };
        sq * 0.018
    } else {
        0.0
    };

    (exhaust_body * body_gain + turbo_tone + pop_sample + buzzer).clamp(-0.85, 0.85)
}
