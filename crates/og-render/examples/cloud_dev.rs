//! TEMPORARY (cloud work): clouds over the physical sky, from the spec in
//! `OG_CLOUDS_DEV`, to a PPM. Deleted before hand-off.
//!   cloud_dev OUT.ppm [--time N]

use glam::{Vec2, Vec3};
use og_render::{
    Background, CirrusKind, CloudKind, Clouds, Environment, Fog, PhysicalAtmosphere, ProceduralSky,
    RenderDesc, RenderScene, RenderTarget, Renderer, day_night,
};
use std::collections::HashMap;
use std::io::Write;
use std::time::Instant;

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

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let out = &args[1];
    let time: u32 = args
        .iter()
        .position(|a| a == "--time")
        .map_or(0, |i| args[i + 1].parse().unwrap());
    let spec = std::env::var("OG_CLOUDS_DEV").unwrap_or_default();
    let mut kv = HashMap::new();
    for p in spec.split_whitespace() {
        let (k, v) = p.split_once('=').unwrap();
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
    if f("still", 0.0) > 0.5 {
        c.lifetime = 0.0;
    }

    // The physical day-night look at `hours`, as og-tests' physical_light.
    let mut scene = RenderScene::new();
    let look = day_night(f("hours", 12.5), 25.0, 70.0).with_atmosphere(&PhysicalAtmosphere::EARTH);
    scene.lighting.light = look.key();
    scene.lighting.environment = Environment {
        sky: ProceduralSky {
            sun_direction: look.sun_direction,
            sun_color: look.sun_color,
            look: Some(look.sky),
        },
        intensity: look.ambient,
        background: Background::Procedural {
            sun_direction: look.sun_direction,
            sun_color: look.sun_color,
        },
        ..Environment::default()
    };
    scene.atmosphere.adaptation = look.adaptation;
    scene.atmosphere.fog = Some(Fog {
        color: look.fog_color,
        sun_color: look.fog_sun.unwrap_or(Fog::default().sun_color),
        density: 0.0,
        height_density: 0.0015,
        height: 0.0,
        falloff: 0.02,
        sky: 0.0,
        ..Default::default()
    });
    c.light_scene(&mut scene);
    scene.atmosphere.clouds = Some(c);

    // The colonnade camera's bearing (-z), turned towards the sun with sun=1,
    // then by yaw, pitched, lifted to height.
    let mut bearing = Vec3::NEG_Z;
    if f("sun", 0.0) > 0.5 {
        let s = look.sun_direction;
        bearing = Vec3::new(s.x, 0.0, s.z).normalize_or(Vec3::NEG_Z);
    }
    let yaw = -f("yaw", 0.0).to_radians();
    let (s, co) = yaw.sin_cos();
    bearing = Vec3::new(
        bearing.x * co - bearing.z * s,
        0.0,
        bearing.x * s + bearing.z * co,
    );
    let pitch = f("pitch", 20.0).to_radians();
    let cam = &mut scene.frame.camera;
    cam.position = Vec3::new(f("x", 0.0), f("height", 14.0), 30.0 + f("z", 0.0));
    cam.target = cam.position + bearing * pitch.cos() + Vec3::Y * pitch.sin();
    cam.far = 100_000.0;
    if let Some(fov) = kv.get("fov") {
        cam.projection = og_render::Projection::Perspective {
            fov_y_degrees: fov.parse().unwrap(),
        };
    }
    match std::env::var("OG_GFX_QUALITY").as_deref() {
        Ok("low") => {
            scene.frame.quality = og_render::RenderQuality::preset(og_render::QualityPreset::Low)
        }
        Ok("medium") => {
            scene.frame.quality = og_render::RenderQuality::preset(og_render::QualityPreset::Medium)
        }
        Ok("high") => {
            scene.frame.quality = og_render::RenderQuality::preset(og_render::QualityPreset::High)
        }
        _ => {}
    }

    let desc = RenderDesc::default();
    let mut renderer = Renderer::new_blocking(&desc).expect("renderer");
    let frames = f("frames", 8.0) as u32;
    for _ in 0..frames {
        renderer
            .render(&scene, &RenderTarget::Offscreen)
            .expect("render");
    }
    if time > 0 {
        let mut gpu = 0.0;
        let bake = std::env::var_os("BAKE").is_some();
        for _ in 0..time {
            if bake {
                scene.frame.tick += 120;
            }
            renderer
                .render(&scene, &RenderTarget::Offscreen)
                .expect("render");
            let w = Instant::now();
            renderer.wait_idle().expect("idle");
            gpu += w.elapsed().as_secs_f64();
        }
        println!("gpu={:.3}", gpu * 1000.0 / f64::from(time));
        if std::env::var_os("PASSES").is_some() {
            static START: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();
            renderer.set_clock(Some(|| {
                START.get_or_init(Instant::now).elapsed().as_secs_f64() * 1000.0
            }));
            for _ in 0..time {
                if bake {
                    scene.frame.tick += 120;
                }
                renderer
                    .render(&scene, &RenderTarget::Offscreen)
                    .expect("render");
            }
            let timed = renderer.gpu_timings(true);
            renderer.set_clock(None);
            let mut total = std::collections::BTreeMap::<String, f64>::new();
            for pass in timed.iter().flat_map(|f| &f.passes) {
                if let Some(ms) = pass.ms() {
                    *total.entry(pass.name.clone()).or_default() += ms;
                }
            }
            let mut rows: Vec<_> = total.into_iter().collect();
            rows.sort_by(|a, b| b.1.total_cmp(&a.1));
            for (name, ms) in rows.iter().take(12) {
                print!(" {name}={:.3}", ms / timed.len().max(1) as f64);
            }
            println!();
        }
    }
    let img = renderer.read_offscreen().expect("capture");
    let mut file = std::fs::File::create(out).unwrap();
    write!(file, "P6\n{} {}\n255\n", img.width, img.height).unwrap();
    let rgb: Vec<u8> = img
        .pixels
        .chunks(4)
        .flat_map(|p| [p[0], p[1], p[2]])
        .collect();
    file.write_all(&rgb).unwrap();
}
