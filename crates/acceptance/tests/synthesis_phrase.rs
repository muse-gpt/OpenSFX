//! Product regression for the phrase export entry `media.render::music::write_phrase`.
//! Owner: OpenSFX. The synthesis contract itself lives upstream; this file
//! proves the export composition — render, quantize, WAV write and refusal.

use media_render::write_phrase;
use media_synthesis::{Articulation, Instrument, PhraseNote};

fn note(at: f32, duration: f32, pitch: u8, articulation: Articulation) -> PhraseNote {
    PhraseNote { at, duration, note: pitch, velocity: 0.9, articulation, glide: 0.04 }
}

fn temp_path(name: &str) -> std::path::PathBuf {
    let mut path = std::env::temp_dir();
    path.push(format!("opensfx-phrase-{}-{name}.wav", std::process::id()));
    path
}

#[test]
fn a_phrase_export_writes_a_decodable_wav_at_the_declared_rate() {
    let path = temp_path("export");
    let notes = [
        note(0.0, 0.2, 60, Articulation::Retrigger),
        note(0.2, 0.2, 62, Articulation::Legato),
        note(0.4, 0.3, 64, Articulation::Legato),
    ];
    write_phrase(Instrument::Strings, 7, &notes, path.to_str().unwrap(), 48_000).expect("write phrase");
    let wav = media_codec::parse_wav_pcm16(&std::fs::read(&path).expect("read")).expect("decode");
    assert_eq!(wav.sample_rate, 48_000, "the header must carry the requested rate");
    let expected = media_synthesis::phrase_frame_count(48_000.0, &notes).expect("count");
    assert_eq!(wav.frames.len(), expected, "the file must hold the whole phrase plus tail");
    let peak = wav.frames.iter().flat_map(|f| f.iter()).fold(0.0f32, |a, b| a.max(b.abs()));
    assert!(peak > 0.02, "exported phrase too quiet: {peak}");
    let _ = std::fs::remove_file(&path);
}

#[test]
fn the_export_is_reproducible_and_percussion_refuses_legato() {
    let a = temp_path("repro-a");
    let b = temp_path("repro-b");
    let notes = [
        note(0.0, 0.25, 45, Articulation::Retrigger),
        note(0.25, 0.25, 48, Articulation::BowChange),
    ];
    write_phrase(Instrument::Bass, 3, &notes, a.to_str().unwrap(), 44_100).expect("write a");
    write_phrase(Instrument::Bass, 3, &notes, b.to_str().unwrap(), 44_100).expect("write b");
    assert_eq!(std::fs::read(&a).expect("read a"), std::fs::read(&b).expect("read b"), "same seed must produce the same bytes");
    let _ = std::fs::remove_file(&a);
    let _ = std::fs::remove_file(&b);

    let kick = [
        note(0.0, 0.2, 36, Articulation::Retrigger),
        note(0.2, 0.2, 38, Articulation::Legato),
    ];
    let err = write_phrase(Instrument::Kick, 1, &kick, "unused.wav", 48_000).expect_err("kick cannot sustain");
    assert!(err.to_string().contains("sustain"), "explicit refusal expected, got: {err}");
}
