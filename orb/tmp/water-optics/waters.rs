//! Scratch: the six kinds of water with the sun in front and behind, by day and by lamplight, and a backlit sea.
use glam::{Mat4, Vec2, Vec3};
use og_render::{Camera, Exposure, LakeForm, LakeOutline, LightDesc, Material, RenderDesc, RenderScene, RenderTarget, Renderer, SeaForm, WaterBody, WaterForm, WaterMedium, shapes};
use std::io::Write;
const KINDS: [(&str, WaterMedium); 6] = [("ocean", WaterMedium::Ocean), ("coastal", WaterMedium::Coastal), ("lake", WaterMedium::Lake), ("river", WaterMedium::River), ("glacial", WaterMedium::Glacial), ("murky", WaterMedium::Murky)];

fn sun(scene: &mut RenderScene, toward: Vec3, night: bool) {
    let toward = toward.normalize();
    scene.lighting.light.direction_to_light = toward;
    scene.lighting.environment.sky.sun_direction = toward;
    if night {
        scene.lighting.light.intensity = 0.0;
        scene.lighting.environment.intensity = 0.004;
    }
}

/// A pool of light sand falling away from the eye, with piles, a jetty and a boulder.
fn pool(medium: WaterMedium, toward: Vec3, night: bool, lamps: bool) -> RenderScene {
    let mut s = RenderScene::new();
    let sand = s.add_material(Material { base_color: [0.42, 0.36, 0.26, 1.0], roughness: 0.9, ..Default::default() });
    let wood = s.add_material(Material { base_color: [0.16, 0.10, 0.06, 1.0], roughness: 0.8, ..Default::default() });
    let white = s.add_material(Material { base_color: [0.8, 0.8, 0.8, 1.0], roughness: 0.8, ..Default::default() });
    let bed = s.add_mesh(shapes::cuboid(Vec3::new(60.0, 0.4, 60.0)));
    s.add_instance(bed, sand, Mat4::from_translation(Vec3::new(0.0, -2.6, -6.0)) * Mat4::from_rotation_x(0.11));
    let pile = s.add_mesh(shapes::cuboid(Vec3::new(0.35, 7.0, 0.35)));
    for x in [-3.0f32, 3.0] { for z in [-9.0f32, -5.0, -1.0] { s.add_instance(pile, wood, Mat4::from_translation(Vec3::new(x, -1.8, z))); } }
    let deck = s.add_mesh(shapes::cuboid(Vec3::new(1.6, 0.15, 11.0)));
    s.add_instance(deck, wood, Mat4::from_translation(Vec3::new(3.0, 1.3, -5.0)));
    let step = s.add_mesh(shapes::cuboid(Vec3::new(0.5, 0.5, 0.5)));
    for i in 0..5 { s.add_instance(step, white, Mat4::from_translation(Vec3::new(-1.0 + 0.2 * i as f32, -0.5 - 0.45 * i as f32, 1.0 - 2.2 * i as f32))); }
    s.world.water.push(WaterBody { optics: medium.optics(), depth: 6.0, form: WaterForm::Lake(LakeForm { outline: LakeOutline::Rect(Vec2::splat(56.0)), exposure: 0.25 }), ..Default::default() });
    sun(&mut s, toward, night);
    s.frame.camera = Camera { position: Vec3::new(0.0, 2.4, 7.0), target: Vec3::new(0.0, -0.6, -3.0), ..Default::default() };
    s.frame.camera.exposure = Exposure::Manual { ev: if night { 0.5 } else { 0.0 } };
    if lamps {
        for (p, c, i) in [(Vec3::new(2.0, 1.1, -3.0), Vec3::new(1.0, 0.72, 0.42), 14.0), (Vec3::new(-1.6, -0.9, -2.5), Vec3::new(0.75, 0.9, 1.0), 6.0)] {
            s.lighting.lights.push(LightDesc { position: p, color: c, intensity: i, range: 12.0, radius: 0.05, cast_shadows: true, ..Default::default() });
        }
    }
    s
}

fn sea(medium: WaterMedium, toward: Vec3) -> RenderScene {
    let mut s = RenderScene::new();
    let state = og_env::ocean::SeaState { wind: Vec2::new(0.0, 13.0), fetch: 0.0, swell: None, choppiness: 0.8 };
    s.world.water.push(WaterBody { optics: medium.optics(), form: WaterForm::Sea(SeaForm { state, endless: true, size: Vec2::splat(1000.0), shore: None }), ..Default::default() });
    sun(&mut s, toward, false);
    s.frame.camera = Camera { position: Vec3::new(0.0, 2.6, 0.0), target: Vec3::new(0.0, 1.7, -10.0), ..Default::default() };
    s.frame.camera.exposure = Exposure::Manual { ev: 0.0 };
    s
}

fn main() {
    let out = std::env::args().nth(1).unwrap();
    std::fs::create_dir_all(&out).unwrap();
    let mode = std::env::args().nth(2).unwrap_or_default();
    let small = mode == "small";
    let auto = Exposure::Auto { compensation: 0.0, min_ev: -10.0, max_ev: 24.0, adapt_speed_up: 0.0, adapt_speed_down: 0.0 };
    if mode == "dive" {
        // Two and a half seconds of a camera sinking through a lake's surface.
        let mut s = pool(WaterMedium::Lake, Vec3::new(-0.3, 0.42, -0.85), false, false);
        s.frame.camera.exposure = Exposure::default();
        let mut r = Renderer::new_blocking(&RenderDesc { width: 1280, height: 720, allow_software: true, ..Default::default() }).unwrap();
        for f in 0..150u64 {
            let t = (f as f32 / 60.0 - 0.4).clamp(0.0, 1.7) / 1.7;
            let y = 0.9 - 2.1 * t * t * (3.0 - 2.0 * t);
            s.frame.camera.position.y = y;
            s.frame.camera.target.y = y - 0.25;
            s.frame.tick = 600 + f;
            r.render(&s, &RenderTarget::Offscreen).unwrap();
            if f % 2 == 0 { std::fs::write(format!("{out}/dive{:03}.png", f / 2), og_render::png(&r.read_offscreen().unwrap())).unwrap(); }
        }
        return;
    }
    let (w, h) = match mode.as_str() { "small" => (480, 270), "time" => (1920, 1080), _ => (1280, 720) };
    let mut views: Vec<(String, RenderScene)> = Vec::new();
    let (front, back) = (Vec3::new(0.35, 0.75, 0.6), Vec3::new(-0.3, 0.42, -0.85));
    for (n, m) in KINDS {
        views.push((format!("{n}-front"), pool(m, front, false, false)));
        views.push((format!("{n}-back"), pool(m, back, false, false)));
        views.push((format!("{n}-dark"), pool(m, front, true, false)));
        views.push((format!("{n}-lamps"), pool(m, front, true, true)));
    }
    for (n, m) in [("sea", WaterMedium::Coastal), ("ocean-sea", WaterMedium::Ocean)] {
        views.push((format!("{n}-back"), sea(m, Vec3::new(0.1, 0.22, -1.0))));
        views.push((format!("{n}-front"), sea(m, Vec3::new(0.3, 0.6, 0.8))));
        let mut s = sea(m, Vec3::new(0.3, 0.6, -0.8));
        s.frame.camera.position.y = -4.0; s.frame.camera.target.y = -3.4;
        views.push((format!("under-{n}"), s));
    }
    for (n, m) in KINDS {
        for (what, toward) in [("front", front), ("back", back)] {
            for (at, y) in [("over", 0.12f32), ("line", 0.0), ("just", -0.12), ("deep", -1.2)] {
                if (at == "over" || at == "line" || at == "just") && !(n == "lake" || n == "glacial") { continue; }
                let mut s = pool(m, toward, false, false);
                s.frame.camera.position.y = y;
                s.frame.camera.target.y = y + if at == "deep" { 0.3 } else { -0.4 };
                views.push((format!("under-{n}-{what}-{at}"), s));
            }
        }
    }
    // Endless water of each kind seen level from in it, up its light.
    for (n, m) in KINDS {
        let mut s = sea(m, Vec3::new(0.3, 0.6, -0.8));
        s.frame.camera.position.y = -2.5; s.frame.camera.target.y = -2.5;
        views.push((format!("level-{n}"), s));
    }
    // A lake's waves close by against a low sun: the field alone raises them.
    for (n, m) in [("lake", WaterMedium::Lake), ("coastal", WaterMedium::Coastal)] {
        let mut s = pool(m, Vec3::new(0.05, 0.22, -1.0), false, false);
        if let WaterForm::Lake(l) = &mut s.world.water[0].form { l.exposure = 1.0; }
        s.atmosphere.wind = Some(og_render::Wind { strength: 0.6, direction: Vec3::new(0.0, 0.0, 1.0), speed: 12.0, ..Default::default() });
        s.frame.camera = Camera { position: Vec3::new(0.0, 0.45, 5.0), target: Vec3::new(0.0, 0.05, 1.5), exposure: Exposure::Manual { ev: 0.0 }, ..Default::default() };
        views.push((format!("crest-{n}"), s));
    }
    let mut s = sea(WaterMedium::Coastal, Vec3::new(0.05, 0.22, -1.0));
    s.frame.camera.position.y = 1.6; s.frame.camera.target = Vec3::new(0.0, 0.9, -4.0);
    views.push(("crest-sea".into(), s));
    // Lamps with shadows over the same water.
    for k in [0usize, 2, 4, 8] {
        let mut s = pool(WaterMedium::Coastal, front, true, false);
        for i in 0..k {
            let a = i as f32 / k as f32 * 6.283;
            let p = Vec3::new(2.4 * a.cos(), if i % 2 == 0 { 0.9 } else { -0.7 }, -2.0 + 3.0 * a.sin());
            s.lighting.lights.push(LightDesc { position: p, color: Vec3::new(1.0, 0.8, 0.55), intensity: 8.0, range: 14.0, radius: 0.05, cast_shadows: true, ..Default::default() });
        }
        views.push((format!("shadowed-{k}"), s));
    }
    // Lamps seen by an eye in the water: one in it, one over it, a spot in it, all of them past the waterline.
    for (n, m) in KINDS {
        let one = |s: &mut RenderScene, p: Vec3, i: f32, kind: og_render::LightKind| s.lighting.lights.push(LightDesc { kind, position: p, color: Vec3::new(1.0, 0.8, 0.55), intensity: i, range: 14.0, radius: 0.05, cast_shadows: true, ..Default::default() });
        for what in ["sunk", "above", "spot", "line", "none"] {
            let mut s = pool(m, front, true, false);
            let y = if what == "line" { 0.0 } else { -1.1 };
            s.frame.camera.position = Vec3::new(0.0, y, 5.0);
            s.frame.camera.target = Vec3::new(0.0, y + if what == "above" { 0.35 } else { -0.05 }, -3.0);
            match what {
                "sunk" => one(&mut s, Vec3::new(1.2, -1.0, -0.5), 8.0, og_render::LightKind::Point),
                "above" => one(&mut s, Vec3::new(0.6, 1.0, 0.5), 20.0, og_render::LightKind::Point),
                "spot" => one(&mut s, Vec3::new(-2.2, -0.3, -0.5), 40.0, og_render::LightKind::Spot { direction: Vec3::new(0.93, -0.35, 0.1), angle_degrees: 14.0, penumbra: 0.4 }),
                "line" => { one(&mut s, Vec3::new(1.2, -0.8, 0.5), 8.0, og_render::LightKind::Point); one(&mut s, Vec3::new(-1.4, 0.8, 0.0), 12.0, og_render::LightKind::Point); }
                _ => {}
            }
            views.push((format!("eye-{n}-{what}"), s));
        }
    }
    for k in [0usize, 2, 4, 8] {
        let mut s = pool(WaterMedium::Coastal, front, true, false);
        s.frame.camera.position = Vec3::new(0.0, -1.1, 5.0); s.frame.camera.target = Vec3::new(0.0, -1.15, -3.0);
        for i in 0..k {
            let a = i as f32 / k as f32 * 6.283;
            let p = Vec3::new(2.4 * a.cos(), if i % 2 == 0 { 0.9 } else { -0.7 }, -2.0 + 3.0 * a.sin());
            s.lighting.lights.push(LightDesc { position: p, color: Vec3::new(1.0, 0.8, 0.55), intensity: 8.0, range: 14.0, radius: 0.05, cast_shadows: true, ..Default::default() });
        }
        views.push((format!("sunken-{k}"), s));
    }
    // The eye astride the waterline, and thirty-two lamps of which two reach the water it is in.
    for (at, y) in [("line", 0.0f32), ("under", -1.1)] {
        for (k, far) in [(0usize, 0usize), (2, 0), (8, 0), (2, 30)] {
            if at == "under" && far == 0 && k != 2 { continue; }
            let mut s = pool(WaterMedium::Coastal, front, true, false);
            s.frame.camera.position = Vec3::new(0.0, y, 5.0); s.frame.camera.target = Vec3::new(0.0, y - 0.05, -3.0);
            for i in 0..k + far {
                let a = i as f32 / k as f32 * 6.283;
                let mut p = Vec3::new(2.4 * a.cos(), if i % 2 == 0 { 0.9 } else { -0.7 }, -2.0 + 3.0 * a.sin());
                if i >= k { let a = (i - k) as f32 / far as f32 * 6.283; p = Vec3::new(60.0 * a.cos(), if i % 2 == 0 { 2.0 } else { -0.7 }, 60.0 * a.sin()); }
                s.lighting.lights.push(LightDesc { position: p, color: Vec3::new(1.0, 0.8, 0.55), intensity: 8.0, range: 14.0, radius: 0.05, cast_shadows: true, ..Default::default() });
            }
            views.push((format!("{at}-lights-{}", k + far), s));
        }
    }
    // The eye sinking through the surface at the low quality and the high.
    for (q, preset) in [("low", og_render::QualityPreset::Low), ("high", og_render::QualityPreset::High)] {
        for (at, y) in [("line", -0.19f32), ("under", -0.23)] {
            let mut s = pool(WaterMedium::Coastal, front, true, true);
            s.frame.quality = og_render::RenderQuality::preset(preset);
            s.frame.camera.position = Vec3::new(0.0, y, 5.0); s.frame.camera.target = Vec3::new(0.0, y - 0.05, -3.0);
            views.push((format!("sink-{q}-{at}"), s));
        }
    }
    let only = std::env::args().nth(3);
    let mut times = std::fs::File::create(format!("{out}/times.txt")).unwrap();
    for (name, mut scene) in views {
        if mode == "auto" { if name.ends_with("dark") || name.ends_with("lamps") { continue; } scene.frame.camera.exposure = auto; }
        if only.as_ref().is_some_and(|o| !o.split(',').any(|o| if mode == "time" { name == o } else { name.contains(o) })) { continue; }
        let mut r = Renderer::new_blocking(&RenderDesc { width: w, height: h, allow_software: true, ..Default::default() }).unwrap();
        static T: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
        T.get_or_init(std::time::Instant::now);
        r.set_clock(Some(|| T.get().unwrap().elapsed().as_secs_f64() * 1e3));
        let frames = match mode.as_str() { "small" => 6, "time" => 260, _ => 24 };
        for tick in 1..=frames {
            scene.frame.tick = std::env::var("OG_T0").ok().and_then(|t| t.parse().ok()).unwrap_or(600u64) + tick;
            r.render(&scene, &RenderTarget::Offscreen).unwrap();
            if tick == 60 { r.gpu_timings(true); }
        }
        let mut passes: std::collections::BTreeMap<String, Vec<f64>> = Default::default();
        for f in r.gpu_timings(true) { passes.entry("frame".into()).or_default().push(f.ms()); for p in &f.passes { if let Some(ms) = p.ms() { passes.entry(p.name.clone()).or_default().push(ms); } } }
        for (p, mut v) in passes { v.sort_by(f64::total_cmp); writeln!(times, "{name}\t{p}\t{}\t{:.4}", v.len(), v[v.len() / 2]).unwrap(); }
        if mode != "time" { std::fs::write(format!("{out}/{name}.png"), og_render::png(&r.read_offscreen().unwrap())).unwrap(); }
        eprintln!("{name}");
    }
}
