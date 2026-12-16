//! A declared delivery master on a layered mix: the measured loudness, the
//! true-peak ceiling, the untouched default and the boundary rejections.

use media_dsp::{measure_loudness, true_peak_db};
use media_render::write_sfx_mix;
use media_synthesis::{Family, SfxMaster, SfxMix, SfxSpec};

fn temp_dir(name: &str) -> std::path::PathBuf {
    let mut path = std::env::temp_dir();
    path.push(format!("opensfx-master-test-{}-{name}", std::process::id()));
    std::fs::create_dir_all(&path).expect("temp dir");
    path
}

fn quiet_mix() -> SfxMix {
    let layer = |pitch: f32| SfxSpec { intensity: 0.12, pitch, ..SfxSpec::new(Family::Impact, 1.2) };
    SfxMix::new().with(0.0, layer(0.9)).with(0.15, layer(1.15))
}

fn interleaved(path: &std::path::Path) -> Vec<f32> {
    let bytes = std::fs::read(path).expect("read wav");
    let wav = media_codec::parse_wav_pcm16(&bytes).expect("decode");
    wav.frames.iter().flat_map(|frame| [frame[0], frame[1]]).collect()
}

#[test]
fn a_declared_master_reaches_the_target_and_respects_the_ceiling() {
    let dir = temp_dir("target");
    let path = dir.join("target.wav");
    let plain = quiet_mix();
    let plain_flat = {
        let file = dir.join("plain.wav");
        assert!(write_sfx_mix(&plain, file.to_str().unwrap(), 44_100).expect("plain mix").is_none(), "未声明母带没有报告");
        interleaved(&file)
    };
    let before = measure_loudness(&plain_flat, 2, 44_100).integrated_lufs;
    let target = (before + 10.0).min(-6.0);
    assert!(target > -40.0, "测试素材太轻: {before}");
    let mix = SfxMix { master: Some(SfxMaster { loudness: target, peak: -1.0, ..SfxMaster::default() }), ..plain };
    let report = write_sfx_mix(&mix, path.to_str().unwrap(), 44_100).expect("mastered").expect("报告");
    let flat = interleaved(&path);
    let measured = measure_loudness(&flat, 2, 44_100).integrated_lufs;
    assert!(report.gain_db > 0.0, "偏轻的总线要被抬起来: {}", report.gain_db);
    assert!((measured - report.after_lufs).abs() < 0.5, "报告与实际一致");
    if report.limited == 0 {
        assert!((measured - target).abs() < 1.0, "未限幅时落在目标附近: {measured} vs {target}");
    }
    assert!(true_peak_db(&flat, 2) <= -0.9, "真峰值压在上限之下: {}", report.peak_db);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn an_over_loud_mix_is_limited_and_reports_the_reduction() {
    let dir = temp_dir("limit");
    let path = dir.join("limit.wav");
    let loud = || SfxSpec { intensity: 1.0, ..SfxSpec::new(Family::Impact, 0.4) };
    let mix = SfxMix {
        master: Some(SfxMaster { loudness: -6.0, peak: -1.0, release: 40.0 }),
        ..SfxMix::new().with(0.0, loud()).with(0.0, loud())
    };
    let report = write_sfx_mix(&mix, path.to_str().unwrap(), 44_100).expect("mastered").expect("报告");
    let flat = interleaved(&path);
    assert!(true_peak_db(&flat, 2) <= -0.9, "限幅之后必须低于上限: {}", report.peak_db);
    assert!(report.limited > 0, "过响的总线必须被限幅");
    assert!(report.reduction_db <= 0.0);
    assert!(report.peak_before_db > report.peak_db, "限幅确实压低了峰值");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn an_out_of_range_master_rejects_before_anything_is_written() {
    let dir = temp_dir("reject");
    let path = dir.join("reject.wav");
    for master in [
        SfxMaster { loudness: 3.0, ..SfxMaster::default() },
        SfxMaster { peak: 2.0, ..SfxMaster::default() },
        SfxMaster { release: 0.0, ..SfxMaster::default() },
    ] {
        let mix = SfxMix { master: Some(master), ..quiet_mix() };
        let error = write_sfx_mix(&mix, path.to_str().unwrap(), 44_100).expect_err("越界母带");
        assert_eq!(error.code(), "invalid_input", "{master:?}");
        assert!(!path.exists(), "被拒的母带不写文件");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_master_declaration_takes_defaults_and_rejects_unknown_fields() {
    let partial = SfxMix::from_json(
        r#"{"events":[{"family":"tick","duration":0.1}],"master":{"loudness":-14}}"#,
    )
    .expect("只写目标响度");
    assert_eq!(partial.master, Some(SfxMaster { loudness: -14.0, ..SfxMaster::default() }));
    assert!(partial.to_json().expect("json").contains("\"peak\":-1.0"), "缺省字段写回时落显式值");
    assert!(SfxMix::from_json(r#"{"master":{"loudness":-14,"mode":"loud"}}"#).is_err(), "未知字段拒绝");
    assert!(SfxMix::from_json(r#"{"master":{"loudness":-99}}"#).is_err(), "目标响度有下界");
}
