//! Migrated from boost.rs `projects/media/media.synthesis/src/instruments.rs` at `fc1619cb3a04`.
//! Owner: OpenSFX. Upstream keeps production code and public contracts only.
//! This file is the authoritative detailed regression for that unit.

use media_synthesis::*;

#[test]
fn portamento_holds_the_scored_pitch_and_obeys_the_arrival_time() {
    // Count rising zero crossings on two plateaus and a logarithmic glide.
    for rate in [44100, 48000] {
        let mut s = InstrumentSpec::new(Instrument::GlideBass, 45);
        s.duration = 1.0;
        let targets = [
            ExpressionPoint { at: 0.3, note: 45.0, pressure: 1.0 },
            ExpressionPoint { at: 0.5, note: 57.0, pressure: 0.8 },
        ];
        let audio = render_stroke(&s, &targets, rate as f32).unwrap();
        for (start, expected) in [(1, 22), (3, 32), (5, 44)] {
            let cycles = audio[rate * start / 10..rate * (start + 2) / 10].windows(2)
                .filter(|pair| pair[0][0] < 0.0 && pair[1][0] >= 0.0).count();
            assert!(cycles.abs_diff(expected) <= 1, "{start}: {cycles} cycles");
        }
        assert!(render_stroke(&s, &[targets[1], targets[0]], rate as f32).is_err());
        for bad in [
            ExpressionPoint { at: 1.1, ..targets[0] },
            ExpressionPoint { pressure: f32::NAN, ..targets[0] },
            ExpressionPoint { note: 109.0, ..targets[0] },
        ] {
            assert!(render_stroke(&s, &[bad], rate as f32).is_err());
        }
        s.instrument = Instrument::Kick;
        assert!(render_stroke(&s, &targets, rate as f32).is_err());
    }
}


    #[cfg(windows)]
    fn fnv1a64(bytes: &[u8]) -> u64 {
        let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
        for byte in bytes {
            hash ^= u64::from(*byte);
            hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
        }
        hash
    }

    #[test]
    fn names_round_trip_and_kebab_matches_the_serde_tag() {
        for instrument in Instrument::ALL {
            assert_eq!(Instrument::parse(instrument.as_str()), Some(instrument));
            let json = serde_json::to_string(&instrument).expect("serialisable");
            assert_eq!(json, format!("\"{}\"", instrument.as_str()));
        }
        assert_eq!(Instrument::parse("theremin"), None);
    }

    #[test]
    fn midi_note_69_is_concert_a() {
        assert!((midi_to_hz(69) - 440.0).abs() < 1e-3);
        assert!((midi_to_hz(60) - 261.625_55).abs() < 0.01);
    }

    #[test]
    fn every_instrument_renders_audible_finite_samples_at_the_contract_length() {
        for instrument in Instrument::ALL {
            let spec = InstrumentSpec::new(instrument, if instrument.is_pitched() { 60 } else { 36 });
            let samples = render_instrument(&spec, 44_100.0).expect("valid spec");
            assert_eq!(samples.len(), (spec.duration * 44_100.0).round() as usize, "{} length", instrument.as_str());
            let peak = samples.iter().fold(0.0_f32, |peak, frame| peak.max(frame[0].abs()));
            assert!(peak > 0.01, "{} is silent (peak {peak})", instrument.as_str());
            assert!(peak <= 1.0 + 1e-6, "{} clips (peak {peak})", instrument.as_str());
            assert!(samples.iter().all(|frame| frame[0].is_finite() && frame[1].is_finite()));
        }
    }

    #[test]
    fn same_spec_and_seed_reproduces_byte_identically() {
        for instrument in Instrument::ALL {
            let spec = InstrumentSpec::new(instrument, 57);
            let a = render_instrument(&spec, 48_000.0).expect("a");
            let b = render_instrument(&spec, 48_000.0).expect("b");
            assert_eq!(a, b, "{} must be deterministic", instrument.as_str());
        }
    }

    #[test]
    fn different_seeds_change_noise_but_not_length() {
        let mut a = InstrumentSpec::new(Instrument::Snare, 60);
        a.seed = 3;
        let mut b = a;
        b.seed = 11;
        let first = render_instrument(&a, 44_100.0).expect("a");
        let second = render_instrument(&b, 44_100.0).expect("b");
        assert_eq!(first.len(), second.len());
        assert_ne!(first, second, "the noise stream must follow the seed");
    }

    #[test]
    fn range_contract_rejects_out_of_bounds() {
        let mut spec = InstrumentSpec::new(Instrument::Kick, 36);
        spec.duration = 0.001;
        assert_eq!(render_instrument(&spec, 44_100.0).expect_err("short").code(), "invalid_input");

        let mut spec = InstrumentSpec::new(Instrument::Kick, 36);
        spec.note = 12;
        assert_eq!(render_instrument(&spec, 44_100.0).expect_err("note").code(), "invalid_input");

        let mut spec = InstrumentSpec::new(Instrument::Kick, 36);
        spec.gain = 1.5;
        assert_eq!(render_instrument(&spec, 44_100.0).expect_err("gain").code(), "invalid_input");

        assert_eq!(render_instrument(&InstrumentSpec::new(Instrument::Pluck, 60), f32::NAN).expect_err("rate").code(), "invalid_input");
    }

    #[test]
    fn instrument_presets_are_unique_valid_and_named_stably() {
        let names = instrument_preset_names();
        let unique: std::collections::BTreeSet<_> = names.iter().collect();
        assert_eq!(unique.len(), names.len());
        for preset in INSTRUMENT_PRESETS {
            preset.spec.validate().expect("every preset passes the range contract");
            assert_eq!(instrument_preset(preset.name), Some(preset.spec));
        }
        assert_eq!(instrument_preset("theremin"), None);
    }

    /// Exact digits are pinned on the Windows reference host. Other hosts use
    /// different floating-point and libm implementations, so the fingerprint
    /// does not hold bit-for-bit there. Structural and determinism tests still
    /// run on every host.
    #[test]
    #[cfg(windows)]
    fn golden_fingerprint_pins_the_instrument_engine() {
        let mut bytes = Vec::new();
        for instrument in [Instrument::Kick, Instrument::Snare, Instrument::HatClosed, Instrument::Bass, Instrument::Pluck, Instrument::Bell] {
            let spec = InstrumentSpec::new(instrument, 57);
            for frame in render_instrument(&spec, 44_100.0).expect("render") {
                bytes.extend_from_slice(&frame[0].to_bits().to_ne_bytes());
            }
        }
        assert_eq!(fnv1a64(&bytes), 992265080340798733, "instrument constants are pinned");
    }
