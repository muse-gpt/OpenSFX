//! Owner: OpenSFX. Detailed regressions for the FM bell: the inharmonic
//! sidebands, the tone and decay controls and the named preset delivery.

use std::f32::consts::TAU;

use media_render::write_instrument;
use media_synthesis::{Instrument, InstrumentSpec, instrument_preset, instrument_preset_names, midi_to_hz, render_instrument};

const RATE: f32 = 44_100.0;

fn note(tone: f32, decay: f32) -> InstrumentSpec {
    let mut spec = InstrumentSpec::new(Instrument::FmBell, 72);
    spec.duration = 1.5;
    spec.tone = tone;
    spec.decay = decay;
    spec
}

/// 某个频率在给定秒数窗口内的幅度。
fn magnitude_between(frames: &[[f32; 2]], hz: f32, from: f32, to: f32) -> f32 {
    let start = (from * RATE) as usize;
    let end = ((to * RATE) as usize).min(frames.len());
    let mut re = 0.0_f32;
    let mut im = 0.0_f32;
    for (index, frame) in frames.iter().enumerate().take(end).skip(start) {
        let angle = TAU * hz * index as f32 / RATE;
        re += frame[0] * angle.cos();
        im += frame[0] * angle.sin();
    }
    (re * re + im * im).sqrt()
}

fn detail(frames: &[[f32; 2]]) -> f32 {
    let diff: f32 = frames.windows(2).map(|pair| (pair[1][0] - pair[0][0]).powi(2)).sum();
    diff / frames.iter().map(|frame| frame[0] * frame[0]).sum::<f32>()
}

#[test]
fn the_bell_rings_on_inharmonic_sidebands() {
    let samples = render_instrument(&note(0.5, 0.5), RATE).expect("valid");
    let base = midi_to_hz(72);
    let attack = magnitude_between(&samples, base * 1.82, 0.0, 0.15);
    let octave = magnitude_between(&samples, base * 2.0, 0.0, 0.15);
    let tail = magnitude_between(&samples, base * 1.82, 0.9, 1.4);
    assert!(magnitude_between(&samples, base, 0.0, 0.15) > 0.05, "基音存在");
    assert!(attack > octave, "非整数分音强于八度: {attack} vs {octave}");
    assert!(attack > tail * 2.5, "边带在尾音里收敛: {attack} vs {tail}");
}

#[test]
fn tone_and_decay_shape_the_bell() {
    let dull = render_instrument(&note(0.0, 0.5), RATE).expect("valid");
    let bright = render_instrument(&note(1.0, 0.5), RATE).expect("valid");
    assert!(detail(&bright) > detail(&dull), "tone 抬高边带密度");

    let slow = render_instrument(&note(0.6, 0.0), RATE).expect("valid");
    let fast = render_instrument(&note(0.6, 1.0), RATE).expect("valid");
    assert!(detail(&fast) < detail(&slow), "decay 让尾音的边带更早收敛");
}

#[test]
fn the_preset_reaches_a_wav_under_its_own_name() {
    assert!(instrument_preset_names().contains(&"fm-bell"));
    let preset = instrument_preset("fm-bell").expect("预设");
    assert_eq!(preset.instrument, Instrument::FmBell);
    let dir = std::env::temp_dir().join(format!("opensfx-fm-bell-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("temp dir");
    let out = dir.join("fm-bell.wav");
    write_instrument(&preset, out.to_str().expect("utf-8 temp path"), 44_100).expect("write");
    let bytes = std::fs::read(&out).expect("written wav");
    assert_eq!(&bytes[..4], b"RIFF");
    assert_eq!(bytes.len(), 44 + (preset.duration * RATE).round() as usize * 4, "PCM16 立体声长度");
    let _ = std::fs::remove_dir_all(&dir);
}
