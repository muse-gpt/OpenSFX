//! Instrument dynamics: a software-written hit keeps its timbre, a played hit
//! shapes it by velocity, the level stays the gain and the length never moves.

use media_render::music::write_stroke;
use media_synthesis::{Instrument, InstrumentSpec, render_instrument};

fn temp_dir(name: &str) -> std::path::PathBuf {
    let mut path = std::env::temp_dir();
    path.push(format!("opensfx-velocity-test-{}-{name}", std::process::id()));
    std::fs::create_dir_all(&path).expect("temp dir");
    path
}

fn hit(velocity: Option<f32>) -> InstrumentSpec {
    let mut spec = InstrumentSpec::new(Instrument::Snare, 60);
    spec.duration = 0.5;
    spec.velocity = velocity;
    spec
}

#[test]
fn a_played_hit_changes_the_delivery_but_not_its_length() {
    let dir = temp_dir("delivery");
    let plain = dir.join("plain.wav");
    let soft = dir.join("soft.wav");
    write_stroke(&hit(None), &[], plain.to_str().unwrap(), 44_100).expect("plain");
    write_stroke(&hit(Some(0.1)), &[], soft.to_str().unwrap(), 44_100).expect("soft");
    let plain_bytes = std::fs::read(&plain).expect("read plain");
    let soft_bytes = std::fs::read(&soft).expect("read soft");
    assert_eq!(plain_bytes.len(), soft_bytes.len(), "力度不改交付长度");
    assert_ne!(plain_bytes, soft_bytes, "力度必须改音色");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_written_hit_is_the_unplayed_one_and_full_velocity_is_neutral() {
    let none = render_instrument(&hit(None), 44_100.0).expect("valid");
    let full = render_instrument(&hit(Some(1.0)), 44_100.0).expect("valid");
    assert_eq!(none, full, "满力度等于不写力度");
    let json = serde_json::to_string(&hit(None)).expect("json");
    assert!(!json.contains("velocity"), "缺省不落字段: {json}");
    let with = serde_json::to_string(&hit(Some(0.35))).expect("json");
    assert!(with.contains("\"velocity\":0.35"), "{with}");
}

#[test]
fn a_soft_hit_is_darker_and_shorter_at_the_same_level() {
    let loud = render_instrument(&hit(Some(1.0)), 44_100.0).expect("valid");
    let soft = render_instrument(&hit(Some(0.2)), 44_100.0).expect("valid");
    let detail = |frames: &[[f32; 2]]| {
        let diff: f32 = frames.windows(2).map(|pair| (pair[1][0] - pair[0][0]).powi(2)).sum();
        diff / frames.iter().map(|frame| frame[0] * frame[0]).sum::<f32>()
    };
    assert!(detail(&soft) < detail(&loud), "轻触更暗: {} vs {}", detail(&soft), detail(&loud));
    let peak = |frames: &[[f32; 2]]| frames.iter().fold(0.0_f32, |acc, frame| acc.max(frame[0].abs()));
    let ratio = peak(&soft) / peak(&loud);
    assert!((0.75..=1.25).contains(&ratio), "力度不该缩放电平: {ratio}");
    assert!(soft[(soft.len() / 2)..].iter().map(|frame| frame[0].abs()).sum::<f32>() <
        loud[(loud.len() / 2)..].iter().map(|frame| frame[0].abs()).sum::<f32>(), "轻触尾音更短");
}

#[test]
fn an_out_of_range_velocity_is_rejected() {
    for velocity in [1.5_f32, -0.25, f32::NAN] {
        let error = render_instrument(&hit(Some(velocity)), 44_100.0).expect_err("越界力度");
        assert_eq!(error.code(), "invalid_input", "{velocity}");
        assert!(error.to_string().contains("velocity"), "{error}");
    }
}
