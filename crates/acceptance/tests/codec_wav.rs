//! Migrated from boost.rs `projects/media/media.codec/src/wav.rs` at `fc1619cb3a04`.
//! Owner: OpenSFX. Upstream keeps production code and public contracts only.
//! This file is the authoritative detailed regression for that unit.

use media_codec::*;


    use media_codec::wav::write_wav_f32;
    fn temp_path(name: &str) -> std::path::PathBuf {
        let mut path = std::env::temp_dir();
        let unique = format!("media-codec-wav-test-{}-{name}", std::process::id());
        path.push(unique);
        std::fs::create_dir_all(&path).expect("temp dir");
        path.push(name);
        path
    }

    #[test]
    fn pcm16_round_trip_keeps_the_declared_rate() {
        let path = temp_path("pcm16.wav");
        let samples = [0i16, 32767, -32768, 1000];
        write_wav(path.to_str().unwrap(), &samples, 48_000).expect("write");
        let bytes = std::fs::read(&path).expect("read");
        let wav = parse_wav_pcm16(&bytes).expect("pcm16 decodes");
        assert_eq!(wav.sample_rate, 48_000);
        assert_eq!(wav.frames.len(), 2);
        assert!((wav.frames[0][0] - 0.0).abs() < 1e-9);
        assert!((wav.frames[0][1] - 32767.0 / 32768.0).abs() < 1e-6);
        assert!((wav.frames[1][0] - (-1.0)).abs() < 1e-6);
        assert!((wav.frames[1][1] - 1000.0 / 32768.0).abs() < 1e-6);
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn float_round_trip_keeps_headroom_values() {
        let path = temp_path("float.wav");
        let samples = [0.25f32, -0.5, 1.75, -2.0];
        write_wav_f32(path.to_str().unwrap(), &samples, 44_100).expect("write");
        let bytes = std::fs::read(&path).expect("read");
        let wav = parse_wav_f32(&bytes).expect("float decodes");
        assert_eq!(wav.sample_rate, 44_100);
        assert_eq!(wav.frames, vec![[0.25, -0.5], [1.75, -2.0]]);
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn formats_are_explicit_and_never_cross_read() {
        let pcm = temp_path("cross-pcm.wav");
        let flt = temp_path("cross-float.wav");
        write_wav(pcm.to_str().unwrap(), &[0, 1], 8_000).expect("write");
        write_wav_f32(flt.to_str().unwrap(), &[0.0, 1.0], 8_000).expect("write");
        assert!(parse_wav_f32(&std::fs::read(&pcm).expect("read")).is_none(), "PCM16 must not decode as float");
        assert!(parse_wav_pcm16(&std::fs::read(&flt).expect("read")).is_none(), "float must not decode as PCM16");
        let _ = std::fs::remove_file(&pcm);
        let _ = std::fs::remove_file(&flt);
    }

    #[test]
    fn zero_rate_is_rejected() {
        assert_eq!(write_wav("unused.wav", &[], 0).expect_err("zero rate").code(), "invalid_input");
        assert_eq!(write_wav_f32("unused.wav", &[], 0).expect_err("zero rate").code(), "invalid_input");
    }
