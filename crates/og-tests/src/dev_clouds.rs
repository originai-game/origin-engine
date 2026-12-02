//! TEMPORARY (cloud work): one scene, `cloudscape-dev`, built from the spec
//! in `OG_CLOUDS_DEV` ("key=value ..."). Deleted before hand-off.

use crate::registry::{GfxScene, SceneDef};
use crate::review::clouds::aloft::sky_view;
use crate::sky_scenes::{clouded, physical_sky_scene};
use glam::{Vec2, Vec3};
use og_render::{CirrusKind, CloudKind, Clouds, PhysicalAtmosphere};

pub const SCENES: &[SceneDef] = &[SceneDef {
    reference: false,
    ..SceneDef::new("cloudscape-dev", build)
}];

fn kind(v: &str) -> CloudKind {
    match v {
        "cu" => CloudKind::Cumulus,
        "cg" => CloudKind::Congestus,
        "sc" => CloudKind::Stratocumulus,
        "st" => CloudKind::Stratus,
        "ns" => CloudKind::Nimbostratus,
        "cb" => CloudKind::Cumulonimbus,
        "ac" => CloudKind::Altocumulus,
        "as" => CloudKind::Altostratus,
        _ => panic!("kind {v}"),
    }
}

fn build(g: &mut GfxScene) -> Result<(), String> {
    let spec = std::env::var("OG_CLOUDS_DEV").unwrap_or_default();
    let mut kv = std::collections::HashMap::new();
    for p in spec.split_whitespace() {
        let (k, v) = p.split_once('=').ok_or(format!("bad {p}"))?;
        kv.insert(k.to_string(), v.to_string());
    }
    let f = |k: &str, d: f32| kv.get(k).map_or(d, |v| v.parse::<f32>().unwrap());
    let mut c = Clouds::default();
    for (name, l) in [("low", &mut c.low), ("middle", &mut c.middle)] {
        if let Some(v) = kv.get(&format!("{name}.kind")) {
            l.kind = kind(v);
        }
        if let Some(v) = kv.get(&format!("{name}.mixkind")) {
            l.mix_kind = kind(v);
        }
        l.mix = f(&format!("{name}.mix"), l.mix);
        l.coverage = f(&format!("{name}.cover"), l.coverage);
        l.density = f(&format!("{name}.density"), l.density);
        l.base = f(&format!("{name}.base"), l.base);
        l.thickness = f(&format!("{name}.thick"), l.thickness);
        l.rain = f(&format!("{name}.rain"), l.rain);
        l.shear = f(&format!("{name}.shear"), l.shear);
        l.wind = Vec2::new(
            f(&format!("{name}.windx"), l.wind.x),
            f(&format!("{name}.windz"), l.wind.y),
        );
    }
    if let Some(v) = kv.get("hi.kind") {
        c.high.kind = match v.as_str() {
            "ci" => CirrusKind::Cirrus,
            "cs" => CirrusKind::Cirrostratus,
            "cc" => CirrusKind::Cirrocumulus,
            _ => panic!("hi.kind {v}"),
        };
    }
    c.high.coverage = f("hi.cover", c.high.coverage);
    let into_sun = f("sun", 0.0) > 0.5;
    let mut scene = clouded(
        physical_sky_scene(f("hours", 12.5), PhysicalAtmosphere::EARTH, into_sun),
        c,
    );
    if f("still", 0.0) > 0.5
        && let Some(c) = scene.atmosphere.clouds.as_mut()
    {
        c.lifetime = 0.0;
    }
    let yaw = -f("yaw", 0.0).to_radians();
    if yaw != 0.0 {
        let cam = &mut scene.frame.camera;
        let v = cam.target - cam.position;
        let (s, co) = yaw.sin_cos();
        cam.target = cam.position + Vec3::new(v.x * co - v.z * s, v.y, v.x * s + v.z * co);
    }
    g.scene = sky_view(scene, f("height", 14.0), f("pitch", 20.0));
    let shift = Vec3::new(f("x", 0.0), 0.0, f("z", 0.0));
    g.scene.frame.camera.position += shift;
    g.scene.frame.camera.target += shift;
    if let Some(fov) = kv.get("fov") {
        g.scene.frame.camera.projection = og_render::Projection::Perspective {
            fov_y_degrees: fov.parse::<f32>().unwrap(),
        };
    }
    g.frames = f("frames", g.frames as f32) as u32;
    Ok(())
}
