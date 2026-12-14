//! Migrated from boost.rs `projects/media/media.synthesis/src/voices.rs` at `fc1619cb3a04`.
//! Owner: OpenSFX. Upstream keeps production code and public contracts only.
//! This file is the authoritative detailed regression for that unit.

use media_synthesis::*;

#[test]
fn stylus_components_reconstruct_the_original_and_bounce_starts_late() {
    use media_synthesis::spec::StylusLayers;
    let mut s = SfxSpec::new(Family::Stylus, 0.4).with(31, 0.82, 0.6);
    let full = render(&s, 48000.0).unwrap();
    let mut layer = |contact, rebound, surface| {
        s.layers = Some(StylusLayers { contact, rebound, surface });
        render(&s, 48000.0).unwrap()
    };
    let hit = layer(1.0, 0.0, 0.0);
    let bounce = layer(0.0, 1.0, 0.0);
    let texture = layer(0.0, 0.0, 1.0);
    assert!(bounce[..1728].iter().all(|x| x[0] == 0.0));
    assert!(bounce[1729..].iter().any(|x| x[0].abs() > 0.01));
    assert!(texture[5000..].iter().any(|x| x[0].abs() > 0.001));
    for i in 0..full.len() {
        for c in 0..2 {
            assert!((hit[i][c] + bounce[i][c] + texture[i][c] - full[i][c]).abs() < 1e-6);
        }
    }
}

#[test]
fn moving_wing_crosses_the_listener_and_distance_changes_normalized_detail() {
    use media_synthesis::spec::SoundPosition;
    let mut s = SfxSpec::new(Family::Wing, 1.0).with(47, 1.0, 0.85);
    let near = SoundPosition { at: 0.0, pan: 0.0, distance: 1.0 };
    let detail = |x: &[[f32; 2]]| {
        let mono = |frame: [f32; 2]| frame[0] + frame[1];
        x.windows(2).map(|p| (mono(p[1]) - mono(p[0])).powi(2)).sum::<f32>()
            / x.iter().map(|p| mono(*p).powi(2)).sum::<f32>()
    };
    let reference = render(&s, 44100.0).unwrap();
    s.path = vec![near];
    assert_eq!(render(&s, 44100.0).unwrap(), reference);
    s.path[0].distance = 20.0;
    assert!(detail(&render(&s, 44100.0).unwrap()) < 0.55 * detail(&reference));
    s.path = vec![SoundPosition { pan: -1.0, ..near }, SoundPosition { at: 1.0, pan: 1.0, ..near }];
    let pass = render(&s, 44100.0).unwrap();
    let power = |frames: &[[f32; 2]], channel: usize| frames.iter().map(|x| x[channel].powi(2)).sum::<f32>();
    assert!(power(&pass[..15435], 0) > power(&pass[..15435], 1) * 2.0);
    assert!(power(&pass[28665..], 1) > power(&pass[28665..], 0) * 2.0);
    s.path[1].at = 0.0;
    assert!(render(&s, 44100.0).is_err());
    s.path[1].at = 0.5;
    s.path[1].distance = -1.0;
    assert!(render(&s, 44100.0).is_err());
}

#[test]
fn foley_keeps_deterministic_material_and_distance_cues() {
    let render_voice = |family, seed| render(&SfxSpec::new(family, 0.75).with(seed, 1.0, 0.6), 48_000.0).unwrap();
    for family in [Family::Wing, Family::Flock, Family::ValleyWind, Family::Stylus] {
        let take = render_voice(family, 11);
        assert_eq!(take.len(), 36_000);
        assert!(take.iter().flatten().all(|v| v.is_finite()));
        assert!(take.iter().any(|p| p[0].abs() > 0.005));
        assert_eq!(take, render_voice(family, 11));
        assert_ne!(take, render_voice(family, 13));
    }
    let detail = |family| {
        let x = render_voice(family, 11);
        let changes: f32 = x.windows(2).map(|p| (p[1][0] - p[0][0]).powi(2)).sum();
        changes / x.iter().map(|p| p[0].powi(2)).sum::<f32>()
    };
    assert!(detail(Family::Flock) < detail(Family::Wing));
}


    use media_dsp::Rng;
    use media_synthesis::spec::{PRESETS, preset};

    /// FNV-1a over the raw little-endian f32 bytes of the interleaved buffer.
    /// A single flipped sample changes the digest, so this is the waveform
    /// lock for the byte-for-byte reproducibility contract.
    ///
    /// Exact digits are pinned on the Windows reference host. Other hosts use
    /// different floating-point and libm implementations, so the digests do
    /// not hold bit-for-bit there. Structural and determinism tests still run
    /// on every host.
    #[cfg(windows)]
    fn fnv1a64(frames: &[[f32; 2]]) -> u64 {
        let mut h: u64 = 0xcbf2_9ce4_8422_2325;
        for frame in frames {
            for sample in frame {
                for byte in sample.to_le_bytes() {
                    h ^= byte as u64;
                    h = h.wrapping_mul(0x0000_0100_0000_01b3);
                }
            }
        }
        h
    }

    #[cfg(windows)]
    #[derive(Clone, Copy)]
    struct Golden {
        frames: usize,
        digest: u64,
        sum: f64,
        peak: f32,
    }

    #[cfg(windows)]
    fn check(label: &str, got: &[[f32; 2]], want: Golden) {
        assert_eq!(got.len(), want.frames, "{label}: frame count");
        let mut sum: f64 = 0.0;
        let mut peak: f32 = 0.0;
        for frame in got {
            for sample in frame {
                assert!(sample.is_finite(), "{label}: non-finite sample {sample}");
                sum += f64::from(*sample);
                peak = peak.max(sample.abs());
            }
        }
        assert_eq!(fnv1a64(got), want.digest, "{label}: waveform digest");
        assert_eq!(sum, want.sum, "{label}: sample sum");
        assert_eq!(peak, want.peak, "{label}: peak");
    }

    const SR: f32 = 44_100.0;

    /// Golden values captured from the OpenSFX core on the Windows reference
    /// host (`6ecfb695`, pure xorshift32 stream, verbatim constants).
    #[test]
    #[cfg(windows)]
    fn every_family_matches_the_source_waveform() {
        let cases = [
            (Family::Whoosh, Golden { frames: 26_460, digest: 0x6b10_3865_b612_7dfd, sum: 19.544_872_251_184_53, peak: 0.204_734_76 }),
            (Family::Impact, Golden { frames: 26_460, digest: 0xdcb6_9391_5d4f_76e9, sum: 44.622_097_919_723_83, peak: 0.658_452_1 }),
            (Family::Riser, Golden { frames: 26_460, digest: 0x67b3_b998_d4fd_4065, sum: 2.468_728_439_973_07, peak: 0.419_208_68 }),
            (Family::Tick, Golden { frames: 26_460, digest: 0x090d_50bb_dc41_c4e9, sum: -0.754_346_335_420_101_9, peak: 0.696_040_5 }),
            (Family::Glitch, Golden { frames: 26_460, digest: 0x88a5_ffd9_d099_f48d, sum: -0.494_974_732_398_986_8, peak: 0.247_487_37 }),
            (Family::Sub, Golden { frames: 26_460, digest: 0x55b6_3f14_2cae_7959, sum: -34.712_438_108_681_07, peak: 0.705_396_6 }),
            (Family::Ambience, Golden { frames: 26_460, digest: 0x0dc8_b1ff_7747_7c71, sum: 6.672_510_154_879_813, peak: 0.034_578_606 }),
            (Family::Sparkle, Golden { frames: 26_460, digest: 0x1fca_0dca_5881_0141, sum: -1.145_603_428_921_045_7, peak: 0.410_707_62 }),
        ];
        for (family, want) in cases {
            let got = render(&SfxSpec::new(family, 0.6), SR).expect("valid");
            check(family.as_str(), &got, want);
        }
    }

    #[test]
    #[cfg(windows)]
    fn every_preset_matches_the_source_waveform() {
        let wants: [Golden; 10] = [
            Golden { frames: 39_690, digest: 0x1cf7_6dfe_b3be_04ed, sum: -100.499_172_275_490_88, peak: 0.180_684_73 },
            Golden { frames: 30_870, digest: 0xab2b_0732_f960_248d, sum: -16.800_137_780_605_304, peak: 0.325_391_77 },
            Golden { frames: 61_740, digest: 0x95dd_c527_72c3_2889, sum: 61.082_310_168_931_5, peak: 0.619_919_84 },
            Golden { frames: 19_845, digest: 0x2ea3_7b95_5716_edd9, sum: 18.470_110_334_824_156, peak: 0.673_640_85 },
            Golden { frames: 264_600, digest: 0x529c_174a_02d9_69f5, sum: -3.818_406_189_539_782_5, peak: 0.550_550_16 },
            Golden { frames: 5_292, digest: 0x095f_15a3_49a7_4b29, sum: -0.715_116_534_979_912_7, peak: 0.718_693_85 },
            Golden { frames: 35_280, digest: 0xdb8f_6bc1_0e35_a9b5, sum: 2.969_848_394_393_921, peak: 0.247_487_37 },
            Golden { frames: 97_020, digest: 0x1292_5abd_4fb1_a48d, sum: -32.809_337_804_983_585, peak: 0.703_485_2 },
            Golden { frames: 352_800, digest: 0x81c6_6d1a_3e30_cbed, sum: -108.324_000_460_130_12, peak: 0.070_884_22 },
            Golden { frames: 70_560, digest: 0x1a7a_b4f2_26d8_c721, sum: 0.285_989_317_016_046_13, peak: 0.194_850_61 },
        ];
        for (entry, want) in PRESETS.iter().zip(&wants) {
            let got = render(&preset(entry.name).expect("preset"), SR).expect("valid");
            check(entry.name, &got, want.clone());
        }
    }

    #[test]
    #[cfg(windows)]
    fn variants_lock_pan_sample_rate_and_random_order() {
        // Pan + intensity at a non-default rate: locks the stereo widening and
        // the explicit sample-rate contract.
        let mut whoosh = SfxSpec::new(Family::Whoosh, 0.9).with(23, 1.35, 0.8);
        whoosh.pan = -0.6;
        whoosh.intensity = 0.7;
        check(
            "whoosh@48k",
            &render(&whoosh, 48_000.0).expect("valid"),
            Golden { frames: 43_200, digest: 0xdac2_5d3c_6f1a_3687, sum: -24.718_436_625_818_434, peak: 0.264_277_85 },
        );
        // Second seeds for the two families whose RNG consumption order is the
        // contract: three draws per glitch grid cell, two per sparkle ping.
        check(
            "glitch@seed2",
            &render(&SfxSpec::new(Family::Glitch, 0.8).with(2, 1.0, 0.7), SR).expect("valid"),
            Golden { frames: 35_280, digest: 0xe180_5405_5fc3_ef55, sum: -3.959_797_859_191_894_5, peak: 0.247_487_37 },
        );
        check(
            "sparkle@seed2",
            &render(&SfxSpec::new(Family::Sparkle, 1.6).with(2, 1.1, 0.85), SR).expect("valid"),
            Golden { frames: 70_560, digest: 0xc51a_9a88_761d_6851, sum: -0.025_610_526_718_679_694, peak: 0.228_936_25 },
        );
        check(
            "impact@seed99",
            &render(&SfxSpec::new(Family::Impact, 1.4).with(99, 0.85, 0.25), SR).expect("valid"),
            Golden { frames: 61_740, digest: 0x202c_73b9_7c21_263d, sum: 61.009_690_255_940_214, peak: 0.608_944_06 },
        );
    }

    #[test]
    fn rng_stream_matches_the_source() {
        let mut rng = Rng::new(1);
        let stream: Vec<f32> = (0..1000).map(|_| rng.bipolar()).collect();
        let mut h: u64 = 0xcbf2_9ce4_8422_2325;
        for value in &stream {
            for byte in value.to_le_bytes() {
                h ^= byte as u64;
                h = h.wrapping_mul(0x0000_0100_0000_01b3);
            }
        }
        assert_eq!(h, 0x352a_6430_af0c_d3b4);
        assert_eq!(stream[0], -0.999_874_1);
        assert_eq!(stream[999], -0.874_290_94);
    }

    #[test]
    fn rendering_is_deterministic_per_seed() {
        let spec = SfxSpec::new(Family::Whoosh, 0.5).with(7, 1.0, 0.5);
        let a = render(&spec, SR).expect("valid");
        let b = render(&spec, SR).expect("valid");
        assert_eq!(a.len(), b.len());
        assert!(a.iter().zip(&b).all(|(x, y)| x == y));
    }

    #[test]
    fn different_seeds_change_the_noise() {
        let a = render(&SfxSpec::new(Family::Whoosh, 0.4).with(1, 1.0, 0.5), SR).expect("valid");
        let b = render(&SfxSpec::new(Family::Whoosh, 0.4).with(2, 1.0, 0.5), SR).expect("valid");
        assert!(a.iter().zip(&b).any(|(x, y)| x != y));
    }

    #[test]
    fn every_family_produces_audible_samples() {
        for family in
            [Family::Whoosh, Family::Impact, Family::Riser, Family::Tick, Family::Glitch, Family::Sub, Family::Ambience, Family::Sparkle]
        {
            let samples = render(&SfxSpec::new(family, 0.6), SR).expect("valid");
            let peak = samples.iter().flat_map(|s| s.iter()).fold(0.0f32, |a, b| a.max(b.abs()));
            assert!(peak > 0.02, "{family:?} too quiet: {peak}");
            assert!(peak <= 1.01, "{family:?} clipped: {peak}");
        }
    }

    #[test]
    fn duration_controls_length() {
        let samples = render(&SfxSpec::new(Family::Tick, 0.25), SR).expect("valid");
        assert_eq!(samples.len(), 11_025);
    }

    #[test]
    fn render_rejects_invalid_input() {
        let mut short = SfxSpec::new(Family::Tick, 0.5);
        short.duration = 0.005;
        assert_eq!(render(&short, SR).expect_err("duration below the contract").code(), "invalid_input");
        assert_eq!(render(&SfxSpec::new(Family::Tick, 0.5), 0.0).expect_err("zero rate").code(), "invalid_input");
        assert_eq!(render(&SfxSpec::new(Family::Tick, 0.5), f32::NAN).expect_err("nan rate").code(), "invalid_input");
    }
