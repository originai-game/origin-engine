//! Scratch: a lamp comes on in a warmed display run under TAA; what the next frames draw and cost.
use glam::{Mat4, Vec2, Vec3};
use og_render::*;
fn scene() -> RenderScene {
    let mut s = RenderScene::new();
    let sand = s.add_material(Material { base_color: [0.42, 0.36, 0.26, 1.0], roughness: 0.9, ..Default::default() });
    let bed = s.add_mesh(shapes::cuboid(Vec3::new(60.0, 0.4, 60.0)));
    s.add_instance(bed, sand, Mat4::from_translation(Vec3::new(0.0, -2.6, -6.0)));
    s.world.water.push(WaterBody { optics: WaterMedium::Coastal.optics(), depth: 6.0, form: WaterForm::Lake(LakeForm { outline: LakeOutline::Rect(Vec2::splat(56.0)), exposure: 0.25 }), ..Default::default() });
    s.lighting.light.intensity = 0.0;
    s.lighting.environment.intensity = 0.02;
    s.frame.camera = Camera { position: Vec3::new(0.0, 2.4, 7.0), target: Vec3::new(0.0, -0.6, -3.0), exposure: Exposure::Manual { ev: 0.5 }, ..Default::default() };
    s.frame.display = true;
    s
}
fn mean(p: &[u8]) -> f64 { let n = p.len() / 8; p[n..n * 7].chunks(4).map(|c| c[0] as f64 + c[1] as f64 + c[2] as f64).sum::<f64>() / (n * 6 / 4) as f64 / 3.0 }
fn diff(a: &[u8], b: &[u8]) -> f64 { a.iter().zip(b).map(|(a, b)| a.abs_diff(*b) as f64).sum::<f64>() / a.len() as f64 }
fn main() {
    let (what, warm) = (std::env::args().nth(1).unwrap(), std::env::args().nth(2).unwrap() == "warm");
    let mut s = scene();
    let mut r = Renderer::new_blocking(&RenderDesc { width: std::env::var("W").map_or(1280, |v| v.parse().unwrap()), height: std::env::var("H").map_or(720, |v| v.parse().unwrap()), allow_software: true, ..Default::default() }).unwrap();
    let mut tick = 0u64;
    let mut step = |r: &mut Renderer, s: &mut RenderScene| -> (f64, u32, Vec<u8>, u32, f64) {
        tick += 1; s.frame.tick = 600 + tick;
        let t = std::time::Instant::now();
        let stats = r.render(s, &RenderTarget::Offscreen).unwrap();
        let cpu = t.elapsed().as_secs_f64() * 1e3;
        r.wait_idle().unwrap();
        let ms = t.elapsed().as_secs_f64() * 1e3;
        let skipped = frame_skipped();
        let p = r.read_offscreen().unwrap().pixels;
        std::thread::sleep(std::time::Duration::from_secs_f64((1.0 / 60.0 - t.elapsed().as_secs_f64()).max(0.0)));
        (ms, skipped, p, stats.compile_wait_us, cpu)
    };
    let idle = |label: &str| { let t = std::time::Instant::now(); while { let (a, m) = pipeline_counts(); a != m } { std::thread::sleep(std::time::Duration::from_millis(5)); } println!("{label}: {:?} pipelines, waited {:.0} ms", pipeline_counts(), t.elapsed().as_secs_f64() * 1e3); };
    for _ in 0..30 { step(&mut r, &mut s); }
    idle("first frames");
    for _ in 0..30 { step(&mut r, &mut s); }
    if warm { while r.warm() {} idle("warmed"); }
    let mut before = Vec::new();
    for _ in 0..60 { let f = step(&mut r, &mut s); before.push(f.0); }
    before.sort_by(f64::total_cmp);
    let still = step(&mut r, &mut s).2;
    println!("before: {:.2} ms median, water {:.2}", before[30], mean(&still));
    let asked = pipeline_counts().0;
    if what == "lamp" {
        s.lighting.lights.push(LightDesc { position: Vec3::new(0.0, 0.8, 1.0), color: Vec3::new(1.0, 0.8, 0.55), intensity: 30.0, range: 14.0, radius: 0.05, cast_shadows: true, ..Default::default() });
    } else {
        s.frame.camera.position.y = 0.0; s.frame.camera.target.y = -0.1;
    }
    log_compiles(true); let _ = take_compile_times();
    let frames: Vec<_> = (0..std::env::var("FRAMES").map_or(240, |v| v.parse().unwrap())).map(|i| { let f = step(&mut r, &mut s); for c in take_compile_times() { println!("compiled by frame {i}: {c:?}"); } f }).collect();
    let end = frames.last().unwrap().2.clone();
    for (i, f) in frames.iter().enumerate() {
        if i < 12 || i % 20 == 0 || f.1 > 0 && (i == 0 || frames[i - 1].1 == 0) || f.1 == 0 && i > 0 && frames[i - 1].1 > 0 { println!("{what} {i}\t{:.2} ms\trender call {:.2} ms\tcompile_wait_us {}\tskipped {}\tmean {:.2}\toff the last {:.3}", f.0, f.4, f.3, f.1, mean(&f.2), diff(&f.2, &end)); }
    }
    let worst = frames.iter().map(|f| f.0).fold(0.0, f64::max);
    let lit = frames.iter().position(|f| diff(&f.2, &end) < 0.15 * diff(&frames[0].2, &end).max(0.3));
    println!("{what}: worst {worst:.2} ms, skipped in {} frames, as at the end from frame {lit:?}, pipelines asked after {}", frames.iter().filter(|f| f.1 > 0).count(), pipeline_counts().0 - asked);
    let dir = std::env::args().nth(3).unwrap(); std::fs::create_dir_all(&dir).unwrap();
    for i in [0, 1, 5, 15, 60, 239] { if i >= frames.len() { break; } image(&dir, &format!("{what}{i:03}"), &frames[i].2); }
}
fn image(dir: &str, name: &str, p: &[u8]) { std::fs::write(format!("{dir}/{name}.png"), png(&RgbaImage { width: 1280, height: 720, pixels: p.to_vec() })).unwrap(); }
