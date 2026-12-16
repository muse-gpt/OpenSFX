//! Owner: OpenSFX. Detailed regressions for the reed pipe: the odd-harmonic
//! spectrum, the tone and decay controls and the named preset delivery.

use std::f32::consts::TAU;

use media_render::write_instrument;
use media_synthesis::{Instrument, InstrumentSpec, instrument_preset, instrument_preset_names, midi_to_hz, render_instrument};

const RATE: f32 = 44_100.0;

fn note(tone: f32, decay: f32) -> InstrumentSpec {
    let mut spec = InstrumentSpec::new(Instrument::ReedPipe, 60);
    spec.duration = 1.0;
    spec.tone = tone;
    spec.decay = decay;
    spec
}

fn magnitude(frames: &[[f32; 2]], hz: f32) -> f32 {
    let mut re = 0.0_f32;
    let mut im = 0.0_f32;
    for (index, frame) in frames.iter().enumerate().skip(frames.len() / 3) {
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
fn the_reed_keeps_odd_harmonics() {
    let samples = render_instrument(&note(0.4, 0.5), RATE).expect("valid");
    let fundamental = midi_to_hz(60);
    let first = magnitude(&samples, fundamental);
    let second = magnitude(&samples, fundamental * 2.0);
    let third = magnitude(&samples, fundamental * 3.0);
    assert!(first > 0.05, "基音存在: {first}");
    assert!(second < first * 0.2, "二次谐波几乎不存在: {second} vs {first}");
    assert!(third > second, "三次谐波比二次强: {third} vs {second}");
}

#[test]
fn tone_and_decay_shape_the_reed() {
    let dull = render_instrument(&note(0.0, 0.5), RATE).expect("valid");
    let bright = render_instrument(&note(1.0, 0.5), RATE).expect("valid");
    assert!(detail(&bright) > detail(&dull), "tone 抬高谐波与气声");

    let slow = render_instrument(&note(0.4, 0.0), RATE).expect("valid");
    let fast = render_instrument(&note(0.4, 1.0), RATE).expect("valid");
    assert!(detail(&fast) < detail(&slow), "decay 让气声更快衰减");
}

#[test]
fn the_preset_reaches_a_wav_under_its_own_name() {
    assert!(instrument_preset_names().contains(&"reed-pipe"));
    let preset = instrument_preset("reed-pipe").expect("预设");
    assert_eq!(preset.instrument, Instrument::ReedPipe);
    let dir = std::env::temp_dir().join(format!("opensfx-reed-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("temp dir");
    let out = dir.join("reed.wav");
    write_instrument(&preset, out.to_str().expect("utf-8 temp path"), 44_100).expect("write");
    let bytes = std::fs::read(&out).expect("written wav");
    assert_eq!(&bytes[..4], b"RIFF");
    assert_eq!(bytes.len(), 44 + (preset.duration * RATE).round() as usize * 4, "PCM16 立体声长度");
    let _ = std::fs::remove_dir_all(&dir);
}
