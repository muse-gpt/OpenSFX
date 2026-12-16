//! Owner: OpenSFX. Detailed regressions for the console mixdown: placement and
//! length, fader and bus gain, the sidechain, and the explicit rejections.

use std::path::Path;

use media_codec::{parse_wav_pcm16, write_wav};
use media_dsp::{measure_loudness, true_peak_db};
use media_render::{ConsoleMixSpec, write_console_mix, write_sfx};
use media_synthesis::{Family, SfxSpec};
use serde_json::{Value, json};

fn temp_dir(name: &str) -> std::path::PathBuf {
    let mut path = std::env::temp_dir();
    path.push(format!("opensfx-console-test-{}-{name}", std::process::id()));
    std::fs::create_dir_all(&path).expect("temp dir");
    path
}

/// 一段等幅正弦的 PCM16 立体声 WAV；分轨只需要能解码，不需要真的像素材。
fn tone(path: &Path, rate: u32, seconds: f32, hz: f32, amplitude: f32) {
    let frames = (seconds * rate as f32).round() as usize;
    // `write_wav` 写的是交织立体声，所以每个采样都要写两个声道。
    let mut pcm = Vec::with_capacity(frames * 2);
    for index in 0..frames {
        let phase = std::f32::consts::TAU * hz * index as f32 / rate as f32;
        let value = (phase.sin() * amplitude * f32::from(i16::MAX)) as i16;
        pcm.push(value);
        pcm.push(value);
    }
    write_wav(path.to_str().expect("utf-8 temp path"), &pcm, rate).expect("write tone");
}

fn peak(frames: &[[f32; 2]], rate: u32, from: f32, to: f32) -> f32 {
    let start = (from * rate as f32).round() as usize;
    let end = ((to * rate as f32).round() as usize).min(frames.len());
    frames[start.min(end)..end].iter().fold(0.0_f32, |peak, frame| peak.max(frame[0].abs().max(frame[1].abs())))
}

/// 单个声道的峰值，用来把被压的床声从键声里分离出来。
fn peak_channel(frames: &[[f32; 2]], rate: u32, from: f32, to: f32, channel: usize) -> f32 {
    let start = (from * rate as f32).round() as usize;
    let end = ((to * rate as f32).round() as usize).min(frames.len());
    frames[start.min(end)..end].iter().fold(0.0_f32, |peak, frame| peak.max(frame[channel].abs()))
}

fn spec(value: Value) -> ConsoleMixSpec {
    serde_json::from_value(value).expect("console mix spec")
}

fn render(spec: &ConsoleMixSpec, out: &Path) -> (u32, Vec<[f32; 2]>) {
    let report = write_console_mix(spec, out.to_str().expect("utf-8 temp path")).expect("console mix");
    let bytes = std::fs::read(out).expect("written wav");
    let wav = parse_wav_pcm16(&bytes).expect("pcm16 wav");
    assert_eq!(wav.frames.len(), report.frames, "报告的长度与实际写出的帧数一致");
    (wav.sample_rate, wav.frames)
}

#[test]
fn a_stem_lands_at_its_offset_and_the_mix_keeps_its_length() {
    let dir = temp_dir("offset");
    let stem = dir.join("stem.wav");
    write_sfx(&SfxSpec::new(Family::Riser, 0.25), stem.to_str().expect("utf-8 temp path"), 44_100).expect("stem");
    let mix = spec(json!({
        "duration": 0.5,
        "stems": [{ "src": stem.display().to_string(), "at": 0.2 }],
    }));
    let out = dir.join("mix.wav");
    let (rate, frames) = render(&mix, &out);
    assert_eq!(rate, 44_100);
    assert_eq!(frames.len(), 22_050, "混满声明的半秒");
    assert!(peak(&frames, rate, 0.0, 0.15) < 0.01, "落位之前是静音");
    assert!(peak(&frames, rate, 0.22, 0.42) > 0.05, "落位之后有声");
    assert!(peak(&frames, rate, 0.47, 0.5) < 0.02, "素材结束之后回到静音");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_fader_a_bus_and_a_sidechain_shape_the_delivery() {
    let dir = temp_dir("shape");
    let bed = dir.join("bed.wav");
    let key = dir.join("key.wav");
    tone(&bed, 44_100, 1.0, 220.0, 0.4);
    tone(&key, 44_100, 0.25, 880.0, 1.0);
    let stems = || {
        json!([
            { "src": bed.display().to_string(), "track": "bed" },
            { "src": key.display().to_string(), "track": "key", "at": 0.25, "duration": 0.25 },
        ])
    };
    let out = dir.join("mix.wav");
    let plain = spec(json!({
        "duration": 1.0,
        "stems": stems(),
        "tracks": [{ "name": "bed" }, { "name": "key" }],
    }));
    let (rate, open) = render(&plain, &out);
    let open_bed = peak(&open, rate, 0.6, 0.9);
    assert!(open_bed > 0.3, "未处理的床声保留电平: {open_bed}");

    // 半推子过一条增益 0.5 的总线：电平只剩四分之一。
    let shaped = spec(json!({
        "duration": 1.0,
        "stems": stems(),
        "tracks": [{ "name": "bed", "gain": 0.5, "bus": "drum" }, { "name": "key" }],
        "buses": [{ "name": "drum", "gain": 0.5 }],
    }));
    let (_, quieter) = render(&shaped, &out);
    let shaped_bed = peak(&quieter, rate, 0.6, 0.9);
    assert!((shaped_bed - open_bed * 0.25).abs() < 0.03, "推子与总线串联: {shaped_bed} vs {open_bed}");

    // 侧链：床声全左、键声全右，左声道因此只剩被压的床声。
    let ducked = spec(json!({
        "duration": 1.0,
        "stems": stems(),
        "tracks": [
            { "name": "bed", "pan": -1.0, "duck": { "track": "key", "depth": 24 } },
            { "name": "key", "pan": 1.0 },
        ],
    }));
    let (_, ducked_frames) = render(&ducked, &out);
    let open_side = spec(json!({
        "duration": 1.0,
        "stems": stems(),
        "tracks": [{ "name": "bed", "pan": -1.0 }, { "name": "key", "pan": 1.0 }],
    }));
    let (_, open_frames) = render(&open_side, &out);
    let during = peak_channel(&ducked_frames, rate, 0.3, 0.45, 0);
    let open_during = peak_channel(&open_frames, rate, 0.3, 0.45, 0);
    assert!(during < open_during * 0.9, "键声在响时床声被压低: {during} vs {open_during}");
    let after = peak_channel(&ducked_frames, rate, 0.7, 0.95, 0);
    let after_open = peak_channel(&open_frames, rate, 0.7, 0.95, 0);
    assert!((after - after_open).abs() < 0.02, "键声停下之后回到同一电平: {after} vs {after_open}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_declared_master_delivers_the_target_loudness() {
    let dir = temp_dir("master");
    let quiet = dir.join("quiet.wav");
    tone(&quiet, 44_100, 1.0, 440.0, 0.02);
    let src = quiet.display().to_string();
    let out = dir.join("mix.wav");
    let path = out.to_str().expect("utf-8 temp path");

    let plain = spec(json!({ "duration": 1.0, "stems": [{ "src": src.clone() }] }));
    let report = write_console_mix(&plain, path).expect("plain mix");
    assert!(report.master.is_none(), "未声明母带就没有报告");
    let wav = parse_wav_pcm16(&std::fs::read(&out).expect("written wav")).expect("pcm16 wav");
    assert_eq!(wav.frames.len(), report.frames);
    let open = peak(&wav.frames, wav.sample_rate, 0.1, 0.9);

    let mastered = spec(json!({
        "duration": 1.0,
        "stems": [{ "src": src }],
        "master": { "loudness": -14.0, "peak": -1.0 },
    }));
    let report = write_console_mix(&mastered, path).expect("mastered mix");
    let master = report.master.expect("声明了母带就有报告");
    let wav = parse_wav_pcm16(&std::fs::read(&out).expect("written wav")).expect("pcm16 wav");
    let flat: Vec<f32> = wav.frames.iter().flat_map(|frame| [frame[0], frame[1]]).collect();
    let loudness = measure_loudness(&flat, 2, wav.sample_rate).integrated_lufs;
    assert!((loudness - (-14.0)).abs() < 1.0, "交付响度接近目标: {loudness}");
    assert!(true_peak_db(&flat, 2) <= -0.9, "真峰值压在上限之下");
    assert!((master.after_lufs - loudness).abs() < 0.1, "报告写的是实测值: {} vs {loudness}", master.after_lufs);
    assert!(peak(&wav.frames, wav.sample_rate, 0.1, 0.9) > open * 2.0, "母带把安静的总线抬起来");

    let bad = spec(json!({
        "duration": 1.0,
        "stems": [{ "src": quiet.display().to_string() }],
        "master": { "loudness": 6.0 },
    }));
    let refused = dir.join("refused.wav");
    let error = write_console_mix(&bad, refused.to_str().expect("utf-8 temp path")).expect_err("越界母带");
    assert!(error.to_string().contains("loudness"), "{error}");
    assert!(!refused.exists(), "被拒的混音不写文件");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_console_mix_rejects_what_it_cannot_mix() {
    let dir = temp_dir("invalid");
    let stem = dir.join("stem.wav");
    write_sfx(&SfxSpec::new(Family::Tick, 0.1), stem.to_str().expect("utf-8 temp path"), 44_100).expect("stem");
    let path = stem.display().to_string();
    let out = dir.join("mix.wav");
    let cases = [
        (json!({ "duration": 0.5, "stems": [{ "src": path.clone(), "track": "ghost" }] }), "undeclared track"),
        (json!({ "duration": 0.5, "stems": [{ "src": path.clone() }], "tracks": [{ "name": "music" }] }), "has no stems"),
        (
            json!({
                "duration": 0.5,
                "stems": [{ "src": path.clone(), "track": "music" }],
                "tracks": [{ "name": "music", "bus": "a" }],
                "buses": [{ "name": "a", "parent": "b" }, { "name": "b", "parent": "a" }],
            }),
            "cycle",
        ),
        (json!({ "duration": 0.4, "stems": [{ "src": path.clone(), "at": 0.3, "duration": 0.2 }] }), "past the"),
        (
            json!({ "duration": 0.5, "stems": [{ "src": path.clone(), "track": "music" }], "tracks": [{ "name": "music", "eq": [0, 48] }] }),
            "shelf",
        ),
    ];
    for (value, needle) in cases {
        let error = write_console_mix(&spec(value), out.to_str().expect("utf-8 temp path")).expect_err(needle);
        assert_eq!(error.code(), "invalid_input", "{error}");
        assert!(error.to_string().contains(needle), "期望 `{needle}` 出现在 {error}");
        assert!(!out.exists(), "被拒的混音不写文件");
    }
    let _ = std::fs::remove_dir_all(&dir);
}
