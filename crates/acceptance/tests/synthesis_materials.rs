//! Contact materials on the sound-effect surface: the untouched default, the
//! per-material delivery, the ring and rejection contracts.

use media_codec::parse_wav_pcm16;
use media_render::write_sfx;
use media_synthesis::{Family, Material, SfxSpec, render};

fn temp_dir(name: &str) -> std::path::PathBuf {
    let mut path = std::env::temp_dir();
    path.push(format!("opensfx-material-test-{}-{name}", std::process::id()));
    std::fs::create_dir_all(&path).expect("temp dir");
    path
}

fn impact(material: Option<Material>, duration: f32) -> SfxSpec {
    let mut spec = SfxSpec::new(Family::Impact, duration);
    spec.material = material;
    spec
}

#[test]
fn an_undeclared_material_keeps_the_family_waveform() {
    let plain = render(&impact(None, 0.4), 44_100.0).expect("valid");
    let neutral = render(&impact(Some(Material::Neutral), 0.4), 44_100.0).expect("valid");
    assert_eq!(plain, neutral, "neutral 必须等于不声明材质");
    assert!(plain.iter().flatten().any(|sample| sample.abs() > 0.01));
}

#[test]
fn each_material_writes_its_own_delivery() {
    let dir = temp_dir("delivery");
    let mut delivered: Vec<(Material, Vec<u8>)> = Vec::new();
    for material in Material::ALL {
        let path = dir.join(format!("{}.wav", material.as_str()));
        write_sfx(&impact(Some(material), 0.4), path.to_str().unwrap(), 44_100).expect("write");
        let bytes = std::fs::read(&path).expect("read");
        let wav = parse_wav_pcm16(&bytes).expect("decode");
        // 材质只改音色，不改事件时长。
        assert_eq!(wav.frames.len(), 17_640, "{} changed the length", material.as_str());
        assert!(wav.frames.iter().flatten().any(|sample| sample.abs() > 0.01), "{} is silent", material.as_str());
        for (other, existing) in &delivered {
            assert_ne!(&bytes, existing, "{} and {} wrote the same bytes", material.as_str(), other.as_str());
        }
        delivered.push((material, bytes));
    }
    assert_eq!(delivered.len(), Material::ALL.len());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn metal_rings_past_the_wood_tail_and_stone_does_not() {
    let tail = |material: Material| -> f32 {
        let frames = render(&impact(Some(material), 0.4), 44_100.0).expect("valid");
        frames[(0.15 * 44_100.0) as usize..].iter().map(|frame| frame[0] * frame[0]).sum()
    };
    let metal = tail(Material::Metal);
    assert!(metal > tail(Material::Wood) * 4.0, "metal {metal}");
    assert!(metal > tail(Material::Stone) * 4.0, "metal {metal}");
}

#[test]
fn only_contact_families_take_a_material() {
    let mut tick = SfxSpec::new(Family::Tick, 0.1);
    tick.material = Some(Material::Glass);
    assert_eq!(render(&tick, 44_100.0).expect("tick takes a material").len(), 4_410);
    for family in [Family::Whoosh, Family::Riser, Family::Sub, Family::Wing] {
        let mut spec = SfxSpec::new(family, 0.3);
        spec.material = Some(Material::Glass);
        let error = render(&spec, 44_100.0).expect_err("material outside the contact families");
        assert_eq!(error.code(), "invalid_input", "{}", family.as_str());
        assert!(error.to_string().contains("impact or tick"), "{error}");
    }
}

#[test]
fn the_material_names_are_stable() {
    let names: Vec<&str> = Material::ALL.iter().map(|material| material.as_str()).collect();
    assert_eq!(names, ["neutral", "wood", "metal", "glass", "stone", "cloth", "water", "paper"]);
    for material in Material::ALL {
        assert_eq!(Material::parse(material.as_str()), Some(material));
    }
    assert_eq!(Material::parse("Metal"), None, "拼写只认 kebab-case");
}
