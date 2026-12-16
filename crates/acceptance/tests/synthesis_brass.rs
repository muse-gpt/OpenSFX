//! Owner: OpenSFX. Detailed regressions for the brass section: the settling
//! brightness, the tone and decay controls and the named preset delivery.

use media_render::write_instrument;
use media_synthesis::{Instrument, InstrumentSpec, instrument_preset, instrument_preset_names, render_instrument};

const RATE: f32 = 44_100.0;

fn spec(tone: f32, decay: f32) -> InstrumentSpec {
    let mut spec = InstrumentSpec::new(Instrument::BrassSection, 60);
    spec.duration = 1.0;
    spec.tone = tone;
    spec.decay = decay;
    spec
}

fn detail(frames: &[[f32; 2]], from: usize, to: usize) -> f32 {
    let slice = &frames[from..to];
    let diff: f32 = slice.windows(2).map(|pair| (pair[1][0] - pair[0][0]).powi(2)).sum();
    diff / slice.iter().map(|frame| frame[0] * frame[0]).sum::<f32>()
}

fn render(spec: &InstrumentSpec) -> Vec<[f32; 2]> {
    render_instrument(spec, RATE).expect("valid")
}

#[test]
fn a_brass_note_opens_bright_and_settles() {
    let samples = render(&spec(0.6, 0.55));
    let early = detail(&samples, 0, 4_410);
    let late = detail(&samples, 20_000, 38_000);
    assert!(early > late * 1.2, "起音更亮、随后变厚: {early} vs {late}");
    assert!(samples.iter().any(|frame| frame[0].abs() > 0.05), "确实发声");
}

#[test]
fn tone_and_decay_shape_the_brightness() {
    let dull = render(&spec(0.0, 0.55));
    let bright = render(&spec(1.0, 0.55));
    assert!(detail(&bright, 0, 8_820) > detail(&dull, 0, 8_820), "tone 抬高亮度");

    let slow = render(&spec(0.6, 0.0));
    let fast = render(&spec(0.6, 1.0));
    assert!(detail(&fast, 20_000, 38_000) < detail(&slow, 20_000, 38_000), "decay 让亮度回落更快");
}

#[test]
fn the_preset_reaches_a_wav_under_its_own_name() {
    assert!(instrument_preset_names().contains(&"brass-section"));
    let preset = instrument_preset("brass-section").expect("预设");
    assert_eq!(preset.instrument, Instrument::BrassSection);
    let dir = std::env::temp_dir().join(format!("opensfx-brass-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("temp dir");
    let out = dir.join("brass.wav");
    write_instrument(&preset, out.to_str().expect("utf-8 temp path"), 44_100).expect("write");
    let bytes = std::fs::read(&out).expect("written wav");
    assert_eq!(&bytes[..4], b"RIFF");
    assert_eq!(bytes.len(), 44 + (preset.duration * RATE).round() as usize * 4, "PCM16 立体声长度");
    let _ = std::fs::remove_dir_all(&dir);
}
