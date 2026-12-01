//! Migrated from boost.rs `projects/media/media.synthesis/src/patterns.rs` at `fc1619cb3a04`.
//! Owner: OpenSFX. Upstream keeps production code and public contracts only.
//! This file is the authoritative detailed regression for that unit.

use media_synthesis::*;


    #[test]
    fn presets_are_unique_named_and_valid() {
        let presets = pattern_presets();
        let names: Vec<_> = presets.iter().map(|preset| preset.name).collect();
        let unique: std::collections::BTreeSet<_> = names.iter().collect();
        assert_eq!(unique.len(), names.len());
        for preset in &presets {
            preset.pattern.validate().expect("every shipped groove passes the contract");
            assert_eq!(pattern_preset(preset.name).as_ref().map(|p| p.total_steps()), Some(16));
            assert!(preset.pattern.tracks.len() >= 2);
        }
        assert!(pattern_preset("no-such-groove").is_none());
        assert_eq!(pattern_preset_names().len(), presets.len());
    }

    #[test]
    fn renders_one_bar_of_audible_deterministic_audio() {
        let pattern = pattern_preset("four-on-floor").expect("preset");
        let samples = render_pattern(&pattern, 44_100.0).expect("render");
        assert_eq!(samples.len(), (pattern.duration_seconds() * 44_100.0).ceil() as usize);
        let peak = samples.iter().fold(0.0_f32, |peak, frame| peak.max(frame[0].abs()));
        assert!(peak > 0.05, "groove is silent (peak {peak})");
        assert!(samples.iter().all(|frame| frame[0].is_finite()));
        let again = render_pattern(&pattern, 44_100.0).expect("render again");
        assert_eq!(samples, again, "patterns must be deterministic");
    }

    #[test]
    fn events_are_sorted_and_match_the_contracted_steps() {
        let pattern = pattern_preset("rock").expect("preset");
        let events = pattern.events();
        assert!(!events.is_empty());
        assert!(events.windows(2).all(|pair| pair[0].step <= pair[1].step));
        assert!(events.iter().all(|event| event.at_seconds >= 0.0 && event.velocity > 0.0));
        let step_seconds = pattern.bar_seconds() / 16.0;
        let first = &events[0];
        assert!((first.at_seconds - first.step as f32 * step_seconds).abs() < 1e-5);
    }

    #[test]
    fn contract_rejects_bad_shapes() {
        let mut bad = pattern_preset("rock").expect("preset");
        bad.bpm = 5.0;
        assert_eq!(render_pattern(&bad, 44_100.0).expect_err("bpm").code(), "invalid_input");

        let mut bad = pattern_preset("rock").expect("preset");
        bad.tracks[0].steps[0] = 1.5;
        assert_eq!(render_pattern(&bad, 44_100.0).expect_err("velocity").code(), "invalid_input");

        let mut bad = pattern_preset("rock").expect("preset");
        bad.tracks.clear();
        assert_eq!(render_pattern(&bad, 44_100.0).expect_err("empty").code(), "invalid_input");

        assert_eq!(render_pattern(&pattern_preset("rock").expect("preset"), 0.0).expect_err("rate").code(), "invalid_input");
    }

    #[test]
    fn pitched_tracks_follow_their_note() {
        let mut bass = PatternTrack::sparse(Instrument::Bass, 16, &[(0, 0.9), (8, 0.9)]);
        bass.note = 36;
        bass.tone = 0.4;
        bass.decay = 0.3;
        bass.pan = 0.0;
        let pattern = DrumPattern { bpm: 120.0, steps_per_bar: 16, bars: 1, tracks: vec![bass] };
        let samples = render_pattern(&pattern, 44_100.0).expect("bass groove");
        let peak = samples.iter().fold(0.0_f32, |peak, frame| peak.max(frame[0].abs()));
        assert!(peak > 0.05, "bass line is silent (peak {peak})");
    }
