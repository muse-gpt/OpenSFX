//! Layered sound-effect mixes: offsets, ordered summation, the full-scale clamp
//! and the one-file delivery this product exports.

use media_codec::parse_wav_pcm16;
use media_render::write_sfx_mix;
use media_synthesis::{Family, MAX_EVENTS, MAX_SECONDS, SfxMix, SfxSpec, render};

fn temp_dir(name: &str) -> std::path::PathBuf {
    let mut path = std::env::temp_dir();
    path.push(format!("opensfx-mix-test-{}-{name}", std::process::id()));
    std::fs::create_dir_all(&path).expect("temp dir");
    path
}

#[test]
fn layers_land_at_their_offsets_and_sum_in_order() {
    let rate = 44_100.0;
    let tick = || SfxSpec::new(Family::Tick, 0.1);
    let alone = render(&tick(), rate).expect("valid");
    // 偏移把整层整体平移，之前的样本逐帧为零。
    let shifted = SfxMix::new().with(0.25, tick()).render(rate).expect("valid");
    let start = (0.25 * rate).round() as usize;
    assert_eq!(shifted.len(), start + alone.len());
    assert!(shifted[..start].iter().all(|frame| *frame == [0.0, 0.0]));
    assert_eq!(&shifted[start..], &alone[..]);

    // 两层同处：样本级等于单层两倍，且总长由最后结束的层决定。
    let quiet = |pan| SfxSpec { intensity: 0.4, pan, ..SfxSpec::new(Family::Tick, 0.1) };
    let one = render(&quiet(0.0), rate).expect("valid");
    let both = SfxMix::new().with(0.0, quiet(0.0)).with(0.0, quiet(0.0)).render(rate).expect("valid");
    for (sum, single) in both.iter().zip(&one) {
        assert_eq!(sum[0], single[0] * 2.0);
        assert_eq!(sum[1], single[1] * 2.0);
    }
    let tail = SfxMix::new().with(0.0, tick()).with(0.3, tick());
    assert_eq!(tail.frame_count(rate).expect("valid"), (0.3 * rate).round() as usize + alone.len());
    assert!((tail.duration_seconds() - 0.4).abs() < 1e-6);
}

#[test]
fn the_sum_clamps_at_full_scale() {
    let rate = 44_100.0;
    let impact = || SfxSpec::new(Family::Impact, 0.3);
    let mixed = SfxMix::new().with(0.0, impact()).with(0.0, impact()).render(rate).expect("valid");
    assert!(mixed.iter().all(|frame| frame[0].abs() <= 1.0 && frame[1].abs() <= 1.0), "叠层必须钳到满刻度");
    // 两层同相一定摸到上限，否则这条断言什么也没证明。
    assert!(mixed.iter().any(|frame| frame[0] == 1.0 || frame[1] == 1.0));
}

#[test]
fn offsets_and_budgets_reject_before_any_render() {
    let rate = 44_100.0;
    let tick = || SfxSpec::new(Family::Tick, 0.1);
    assert_eq!(SfxMix::new().with(-0.5, tick()).render(rate).unwrap_err().code(), "invalid_input");
    assert_eq!(SfxMix::new().with(f32::INFINITY, tick()).render(rate).unwrap_err().code(), "invalid_input");
    assert_eq!(SfxMix::new().with(0.0, tick()).render(0.0).unwrap_err().code(), "invalid_input");
    let crowded = (0..=MAX_EVENTS).fold(SfxMix::new(), |mix, _| mix.with(0.0, tick()));
    assert!(crowded.validate().unwrap_err().to_string().contains(&MAX_EVENTS.to_string()));
    assert!(SfxMix::new().with(MAX_SECONDS, tick()).validate().is_err(), "总时长超预算");
    // 内层错误带事件下标，宿主能指到坏在哪一层。
    let broken = SfxMix::new().with(0.0, tick()).with(0.2, SfxSpec { pitch: 0.0, ..tick() });
    let error = broken.render(rate).unwrap_err();
    assert!(error.context().iter().any(|(key, value)| *key == "event" && value == "1"), "{error:?}");
}

#[test]
fn a_mix_round_trips_through_flat_json() {
    let mix = SfxMix::new().with(0.0, SfxSpec::new(Family::Whoosh, 0.4)).with(0.3, SfxSpec::new(Family::Impact, 0.5));
    let json = mix.to_json().expect("json");
    assert!(json.contains("\"at\":0.3,\"family\":\"impact\""), "偏移与音效字段平铺在同一对象里: {json}");
    assert_eq!(SfxMix::from_json(&json).expect("read back"), mix);
    assert_eq!(SfxMix::new().to_json().expect("json"), "{}", "空叠层不落字段");
    assert!(SfxMix::from_json(r#"{"events":[{"at":-0.1,"family":"tick","duration":0.1}]}"#).is_err());
    assert!(SfxMix::from_json(r#"{"events":[{"family":"tick","duration":0.1,"room":{"size":2.0}}]}"#).is_err(), "内层房间越界");
}

#[test]
fn the_delivery_holds_the_mixed_length_and_repeats() {
    let dir = temp_dir("delivery");
    let a = dir.join("a.wav");
    let b = dir.join("b.wav");
    let mix = SfxMix::new().with(0.0, SfxSpec::new(Family::Impact, 0.2)).with(0.25, SfxSpec::new(Family::Sparkle, 0.2));
    write_sfx_mix(&mix, a.to_str().unwrap(), 44_100).expect("mix");
    write_sfx_mix(&mix, b.to_str().unwrap(), 44_100).expect("mix repeat");
    let bytes = std::fs::read(&a).expect("read");
    // 0.45 秒立体声 PCM16 加 44 字节头：0.25 秒偏移的闪光决定结尾。
    assert_eq!(bytes.len(), 44 + 19_845 * 4);
    let wav = parse_wav_pcm16(&bytes).expect("decode");
    assert_eq!(wav.sample_rate, 44_100);
    assert_eq!(wav.frames.len(), 19_845);
    let peak = |range: std::ops::Range<usize>| {
        wav.frames[range].iter().fold(0.0_f32, |acc, frame| acc.max(frame[0].abs()))
    };
    // 撞击层占 0..8820 帧，闪光层从 11025 帧起，中间是两层的间隔。
    assert!(peak(0..8_820) > 0.05, "撞击层必须出声");
    assert_eq!(peak(8_820..11_025), 0.0, "偏移之前的间隔必须静音");
    assert!(peak(11_025..19_845) > 0.02, "闪光层必须出声");
    assert_eq!(bytes, std::fs::read(&b).expect("read b"), "同一份声明必须逐字节一致");
    let _ = std::fs::remove_dir_all(&dir);
}
