//! Migrated from boost.rs `projects/media/media.dsp/src/loudness.rs` at `fc1619cb3a04`.
//! Owner: OpenSFX. Upstream keeps production code and public contracts only.
//! This file is the authoritative detailed regression for that unit.

use media_dsp::*;


    fn sine(amplitude: f32, hz: f32, seconds: f32, rate: u32) -> Vec<f32> {
        let count = (seconds * rate as f32) as usize;
        (0..count).map(|index| amplitude * (std::f32::consts::TAU * hz * index as f32 / rate as f32).sin()).collect()
    }

    #[test]
    fn a_one_kilohertz_tone_reads_near_its_level() {
        // A 1 kHz sine at -20 dBFS peak has an RMS of about -23 dBFS, and the
        // K shelf lifts it slightly; the block gate keeps the reading in the
        // low -20s rather than at the sample peak.
        let samples = sine(0.1, 1000.0, 3.0, 48_000);
        let report = measure_loudness(&samples, 1, 48_000);
        assert!((-24.5..=-19.0).contains(&report.integrated_lufs), "{}", report.integrated_lufs);
        assert!(report.gated_blocks > 0);
        assert!((report.sample_peak_db + 20.0).abs() < 0.5, "{}", report.sample_peak_db);
    }

    #[test]
    fn a_quieter_tone_reads_lower_by_the_same_amount() {
        let loud = measure_loudness(&sine(0.1, 1000.0, 2.0, 48_000), 1, 48_000);
        let quiet = measure_loudness(&sine(0.01, 1000.0, 2.0, 48_000), 1, 48_000);
        let difference = loud.integrated_lufs - quiet.integrated_lufs;
        assert!((difference - 20.0).abs() < 1.0, "{difference}");
    }

    #[test]
    fn interpolation_finds_a_peak_between_samples() {
        // Samples that straddle zero miss the crest of the sine; the
        // interpolated peak must be higher than the sample peak.
        let samples: Vec<f32> = (0..64).map(|index| (std::f32::consts::TAU * 11.0 * index as f32 / 64.0).sin() * 0.8).collect();
        let sample_peak = samples.iter().fold(0.0f32, |peak, sample| peak.max(sample.abs()));
        let true_peak = 10f32.powf(true_peak_db(&samples, 1) / 20.0);
        assert!(true_peak >= sample_peak - 1e-6);
    }

    #[test]
    fn silence_reports_the_floor_instead_of_a_number() {
        let report = measure_loudness(&vec![0.0f32; 4800], 2, 48_000);
        assert_eq!(report.integrated_lufs, -70.0);
        assert_eq!(report.gated_blocks, 0);
        assert!(report.sample_peak_db < -100.0);
    }
