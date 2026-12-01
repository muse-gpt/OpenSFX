//! Migrated from boost.rs `projects/media/media.dsp/src/lib.rs` at `fc1619cb3a04`.
//! Owner: OpenSFX. Upstream keeps production code and public contracts only.
//! This file is the authoritative detailed regression for that unit.

use media_dsp::*;


    #[test]
    fn a_limiter_keeps_every_sample_under_its_ceiling() {
        let mut samples = vec![0.2f32, 2.0, -3.5, 0.1, 1.4];
        let report = limit_interleaved(&mut samples, -1.0, 50.0, 48_000.0);
        let ceiling = 10f32.powf(-1.0 / 20.0);
        assert!(samples.iter().all(|sample| sample.abs() <= ceiling + 1e-5), "{samples:?}");
        assert_eq!(report.limited, 2, "two samples had to pull the gain down; the rest ride the release");
        assert!(report.max_reduction_db < -8.0, "{}", report.max_reduction_db);
        assert!(report.output_peak_db <= -1.0 + 1e-3, "{}", report.output_peak_db);
    }

    #[test]
    fn a_limiter_never_raises_a_quiet_signal() {
        let original = vec![0.01f32, -0.02, 0.03];
        let mut samples = original.clone();
        let report = limit_interleaved(&mut samples, -1.0, 50.0, 48_000.0);
        assert_eq!(samples, original, "quiet samples pass unchanged");
        assert_eq!(report.limited, 0);
        assert_eq!(report.max_reduction_db, 0.0);
    }

    #[test]
    fn seed_zero_and_one_share_one_stream() {
        let mut a = Rng::new(0);
        let mut b = Rng::new(1);
        for _ in 0..64 {
            assert_eq!(a.next_u32(), b.next_u32());
        }
    }

    #[test]
    fn unit_and_bipolar_stay_in_range() {
        let mut rng = Rng::new(1234);
        for _ in 0..1000 {
            let u = rng.unit();
            assert!((0.0..1.0).contains(&u));
            let b = rng.bipolar();
            assert!((-1.0..1.0).contains(&b));
        }
    }

    #[test]
    fn biquad_passes_dc_at_full_band_edge() {
        // A low-pass well above the signal rate must converge to unity gain on
        // a constant input without inventing values.
        let mut lp = Biquad::low_pass(20_000.0, 0.707, 44_100.0);
        let mut y = 0.0f32;
        for _ in 0..4000 {
            y = lp.process(1.0);
        }
        assert!((y - 1.0).abs() < 1e-3, "dc gain {y}");
    }

    #[test]
    fn envelope_and_glide_shapes_match_contract() {
        assert_eq!(env_ad(0.0, 0.0, 0.1), 1.0);
        assert_eq!(env_ad(0.05, 0.1, 0.1), 0.5);
        assert!((env_ad(0.1, 0.1, 0.1) - 1.0).abs() < 1e-6);
        assert!((env_ad(0.2, 0.1, 0.1) - (-4.5f32).exp()).abs() < 1e-6);
        assert_eq!(glide(0.0, 1.0, 100.0, 400.0), 100.0);
        assert!((glide(1.0, 1.0, 100.0, 400.0) - 400.0).abs() < 1e-3);
        assert!((glide(0.5, 1.0, 100.0, 400.0) - 200.0).abs() < 1e-3);
    }

    #[test]
    fn pan_is_equal_power_and_clamped() {
        let (l, r) = pan_gains(0.0);
        assert!((l - r).abs() < 1e-6);
        assert!((l * l + r * r - 1.0).abs() < 1e-6);
        let (l, r) = pan_gains(-5.0);
        assert!((l - 1.0).abs() < 1e-6 && r.abs() < 1e-6);
    }
