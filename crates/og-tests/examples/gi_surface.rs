//! EXPERIMENT, not for main. The probe field's indirect light at every pixel
//! of a few rooms against og-bake's path tracer, with and without the surface
//! cache's parts (`OGX_GI`). `gi_surface <room> <out dir> <name>`.

use glam::{Mat4, Vec2, Vec3};
use og_bake::trace::{Rng, Tracer, cosine_dir, r2};
use og_render::{
    Camera, ColorSpace, LightDesc, MeshData, RenderScene, RenderTarget, Renderer, StandardMaterial,
    TextureData, shapes,
};
use std::io::Write;

const SIZE: (u32, u32) = (480, 270);
const RED: Vec3 = Vec3::new(0.62, 0.05, 0.04);
const GREEN: Vec3 = Vec3::new(0.06, 0.45, 0.08);
const BLUE: Vec3 = Vec3::new(0.05, 0.12, 0.6);
const WHITE: Vec3 = Vec3::splat(0.75);

struct Block(Vec3, Vec3, Vec3);

struct Room {
    blocks: Vec<Block>,
    /// One mesh over one atlas, as an exported building is, or a material each.
    atlas: bool,
    lamps: Vec<LightDesc>,
    sun: Option<Vec3>,
    eye: Vec3,
    target: Vec3,
}

fn lamp(at: Vec3, power: f32) -> LightDesc {
    LightDesc {
        position: at,
        intensity: power,
        range: 30.0,
        color: Vec3::ONE,
        cast_shadows: true,
        ..Default::default()
    }
}

fn room(name: &str) -> Room {
    let b = |a: [f32; 3], z: [f32; 3], c| Block(a.into(), z.into(), c);
    let shell = |left, right, back| {
        vec![
            b([-3.2, -0.2, -2.7], [3.2, 0.0, 2.7], WHITE),
            b([-3.2, 3.0, -2.7], [3.2, 3.2, 2.7], WHITE),
            b([-3.2, 0.0, -2.7], [-3.0, 3.0, 2.7], left),
            b([3.0, 0.0, -2.7], [3.2, 3.0, 2.7], right),
            b([-3.0, 0.0, -2.7], [3.0, 3.0, -2.5], back),
            b([-3.0, 0.0, 2.5], [3.0, 3.0, 2.7], WHITE),
            b([-1.6, 0.0, -1.4], [-0.6, 1.5, -0.4], WHITE),
            b([1.0, 0.0, -0.6], [1.8, 0.8, 0.2], WHITE),
        ]
    };
    let inside = |blocks, atlas| Room {
        blocks,
        atlas,
        lamps: vec![lamp(Vec3::new(0.4, 2.2, 0.3), 12.0)],
        sun: None,
        eye: Vec3::new(0.0, 1.6, 2.3),
        target: Vec3::new(0.0, 1.2, -1.0),
    };
    match name {
        "plain" => inside(shell(RED, GREEN, WHITE), false),
        "atlas" => inside(shell(RED, GREEN, BLUE), true),
        // Sun through a doorway at the far end, on a red wall opposite.
        "corridor" => Room {
            blocks: vec![
                b([-1.4, -0.2, -8.0], [1.4, 0.0, 4.2], WHITE),
                b([-1.4, 2.8, -8.0], [1.4, 3.0, 4.2], WHITE),
                b([-1.4, 0.0, -8.0], [-1.2, 2.8, 4.2], RED),
                b([1.2, 0.0, -8.0], [1.4, 2.8, -7.2], WHITE),
                b([1.2, 2.2, -7.2], [1.4, 2.8, -6.0], WHITE),
                b([1.2, 0.0, -6.0], [1.4, 2.8, 4.2], WHITE),
                b([-1.2, 0.0, -8.0], [1.2, 2.8, -7.8], WHITE),
                b([-1.2, 0.0, 4.0], [1.2, 2.8, 4.2], WHITE),
            ],
            atlas: false,
            lamps: vec![],
            sun: Some(Vec3::new(0.85, 0.5, 0.05)),
            eye: Vec3::new(0.0, 1.6, 3.6),
            target: Vec3::new(0.0, 1.3, -4.0),
        },
        // A lamp next door: nothing gets through the wall.
        "sealed" => {
            let mut r = inside(shell(WHITE, WHITE, WHITE), false);
            r.blocks.extend([
                b([3.2, -0.2, -2.7], [9.4, 0.0, 2.7], WHITE),
                b([3.2, 3.0, -2.7], [9.4, 3.2, 2.7], WHITE),
                b([9.2, 0.0, -2.7], [9.4, 3.0, 2.7], WHITE),
                b([3.2, 0.0, -2.7], [9.2, 3.0, -2.5], WHITE),
                b([3.2, 0.0, 2.5], [9.2, 3.0, 2.7], WHITE),
            ]);
            r.lamps[0].position = Vec3::new(5.0, 2.0, 0.0);
            r
        }
        _ => panic!("no room {name}"),
    }
}

fn srgb(c: f32) -> u8 {
    let c = c.clamp(0.0, 1.0);
    let s = if c <= 0.0031308 {
        12.92 * c
    } else {
        1.055 * c.powf(1.0 / 2.4) - 0.055
    };
    (s * 255.0).round() as u8
}

fn build(r: &Room) -> (RenderScene, og_bake::Scene) {
    let mut scene = RenderScene::new();
    og_tests::stage::light::dark(&mut scene, 0.0);
    let mut baked = og_bake::Scene::default();
    let parts: Vec<(MeshData, Vec3)> = (r.blocks.iter())
        .map(|Block(a, z, c)| {
            let mut m = shapes::cuboid(*z - *a);
            for v in &mut m.vertices {
                v.position = (Vec3::from(v.position) + (*a + *z) * 0.5).to_array();
            }
            (m, *c)
        })
        .collect();
    let mut add = |m: MeshData, colour: Vec3, map: Option<TextureData>| {
        baked.images.extend(map.iter().map(|t| {
            og_bake::Image {
                width: t.width,
                height: t.height,
                texels: (t.rgba.as_chunks::<4>().0.iter())
                    .map(|p| {
                        let l = og_core::color::srgb8_to_linear;
                        [l(p[0]), l(p[1]), l(p[2]), 1.0]
                    })
                    .collect(),
            }
        }));
        baked.materials.push(og_bake::Material {
            base_color: colour,
            base_map: map.as_ref().map(|_| baked.images.len() - 1),
            ..Default::default()
        });
        baked.meshes.push(og_bake::Mesh {
            positions: m.vertices.iter().map(|v| v.position.into()).collect(),
            normals: m.vertices.iter().map(|v| v.normal.into()).collect(),
            uvs: m.vertices.iter().map(|v| v.uv.into()).collect(),
            indices: m.indices.clone(),
            material: baked.materials.len() - 1,
            ..Default::default()
        });
        let map = map.map(|t| scene.add_texture(t).slot()).unwrap_or_default();
        let material = scene.add_standard_material(StandardMaterial {
            color: colour,
            map,
            roughness: 1.0,
            ..Default::default()
        });
        let mesh = scene.add_mesh(m);
        scene.add_instance(mesh, material, Mat4::IDENTITY);
    };
    if r.atlas {
        // 4 x 4 patches of 32 texels, a colour each.
        let mut rgba = vec![255u8; 128 * 128 * 4];
        for (i, p) in rgba.as_chunks_mut::<4>().0.iter_mut().enumerate() {
            let k = (i / 128 / 32) * 4 + i % 128 / 32;
            let c = parts.get(k).map_or(WHITE, |p| p.1);
            *p = [srgb(c.x), srgb(c.y), srgb(c.z), 255];
        }
        let mut whole = MeshData::default();
        for (k, (m, _)) in parts.into_iter().enumerate() {
            let first = whole.vertices.len() as u32;
            whole.vertices.extend(m.vertices.into_iter().map(|mut v| {
                let corner = Vec2::new((k % 4) as f32, (k / 4) as f32);
                v.uv = ((corner + 0.1 + 0.8 * Vec2::from(v.uv)) / 4.0).to_array();
                v
            }));
            whole.indices.extend(m.indices.iter().map(|i| i + first));
        }
        let t = TextureData {
            width: 128,
            height: 128,
            rgba,
            color_space: ColorSpace::Srgb,
            ..Default::default()
        };
        add(whole, Vec3::ONE, Some(t));
    } else {
        for (m, c) in parts {
            add(m, c, None);
        }
    }
    scene.lighting.lights.extend(r.lamps.iter().copied());
    baked.lights = r.lamps.clone();
    if let Some(to) = r.sun {
        let l = &mut scene.lighting.light;
        l.direction_to_light = to.normalize();
        l.color = Vec3::ONE;
        l.intensity = 20.0;
        l.cast_shadows = true;
        baked.sun = Some(*l);
    }
    scene.frame.quality = og_render::RenderQuality::preset(og_render::QualityPreset::High);
    scene.look.post.gi = Some(Default::default());
    scene.frame.camera = Camera {
        position: r.eye,
        target: r.target,
        ..Default::default()
    };
    (scene, baked)
}

struct Pixel {
    p: Vec3,
    n: Vec3,
    albedo: Vec3,
    direct: Vec3,
    truth: Vec3,
}

fn pixels(r: &Room, t: &Tracer, paths: u32) -> Vec<Pixel> {
    let f = (r.target - r.eye).normalize();
    let right = f.cross(Vec3::Y).normalize();
    let up = right.cross(f);
    let half = (75f32.to_radians() * 0.5).tan();
    let (w, h) = SIZE;
    let mut out: Vec<Option<Pixel>> = (0..w * h).map(|_| None).collect();
    let threads = std::thread::available_parallelism().map_or(8, |n| n.get());
    let chunk = out.len().div_ceil(threads * 8);
    let work = std::sync::Mutex::new(out.chunks_mut(chunk).enumerate());
    std::thread::scope(|s| {
        for _ in 0..threads {
            s.spawn(|| {
                while let Some((k, part)) = { work.lock().unwrap().next() } {
                    for (i, slot) in part.iter_mut().enumerate() {
                        let i = (k * chunk + i) as u32;
                        let x = ((i % w) as f32 + 0.5) / w as f32 * 2.0 - 1.0;
                        let y = 1.0 - ((i / w) as f32 + 0.5) / h as f32 * 2.0;
                        let aspect = w as f32 / h as f32;
                        let d = (f + right * x * half * aspect + up * y * half).normalize();
                        let Some((_, s)) = t.hit(r.eye, d) else {
                            continue;
                        };
                        let mut rng = Rng::new(u64::from(i) * 9781 + 7);
                        let turn = Vec2::new(rng.next_f32(), rng.next_f32());
                        let o = s.position + s.face * t.epsilon * 4.0;
                        let mut sum = Vec3::ZERO;
                        for k in 0..paths {
                            sum += t.radiance(o, cosine_dir(s.normal, r2(k, turn)), &mut rng).0;
                        }
                        let direct = t.direct(s.position, s.normal, s.face, &mut rng, false);
                        *slot = Some(Pixel {
                            p: s.position,
                            n: s.normal,
                            albedo: s.albedo,
                            direct: direct / std::f32::consts::PI,
                            truth: sum / paths as f32,
                        });
                    }
                }
            });
        }
    });
    let none = || Pixel {
        p: Vec3::ZERO,
        n: Vec3::Y,
        albedo: Vec3::ZERO,
        direct: Vec3::ZERO,
        truth: Vec3::ZERO,
    };
    out.into_iter().map(|p| p.unwrap_or_else(none)).collect()
}

fn write(path: &str, colours: impl Iterator<Item = Vec3>) {
    let mut f = std::io::BufWriter::new(std::fs::File::create(path).unwrap());
    write!(f, "P6 {} {} 255\n", SIZE.0, SIZE.1).unwrap();
    for c in colours {
        f.write_all(&[srgb(c.x), srgb(c.y), srgb(c.z)]).unwrap();
    }
}

fn luma(c: Vec3) -> f32 {
    c.dot(Vec3::new(0.2126, 0.7152, 0.0722))
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [name, out, label] = &args[..] else {
        panic!("gi_surface <room> <out dir> <name>")
    };
    let number = |k: &str, d: u32| std::env::var(k).map_or(d, |v| v.parse().unwrap());
    let r = room(name);
    let (mut scene, baked) = build(&r);
    let tracer = Tracer::new(&baked, 24);
    let px = pixels(&r, &tracer, number("OGX_PATHS", 512));
    let points: Vec<[f32; 6]> = (px.iter())
        .map(|p| [p.p.x, p.p.y, p.p.z, p.n.x, p.n.y, p.n.z])
        .collect();
    let mut renderer = Renderer::new_blocking(&og_render::RenderDesc {
        width: 64,
        height: 36,
        ..og_tests::registry::default_desc()
    })
    .unwrap();
    static START: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
    renderer.set_pass_clock(
        Some(|| {
            START
                .get_or_init(std::time::Instant::now)
                .elapsed()
                .as_secs_f64()
                * 1e3
        }),
        true,
    );
    let mut tick = 0;
    let mut run = |renderer: &mut Renderer, scene: &mut RenderScene, frames: u32| {
        for _ in 0..frames {
            tick += 1;
            scene.frame.tick = tick;
            renderer.render(scene, &RenderTarget::Offscreen).unwrap();
        }
        renderer.read_offscreen().unwrap();
    };
    let mean = |a: &[[f32; 4]]| a.iter().map(|v| luma(Vec3::from_slice(v))).sum::<f32>();
    // Its light as it comes in.
    let frames = number("OGX_FRAMES", 3000);
    let mut seen = Vec::new();
    for at in [8, 16, 32, 64, 128, 256, 512, frames] {
        run(
            &mut renderer,
            &mut scene,
            at - seen.last().map_or(0, |s: &(u32, f32)| s.0),
        );
        seen.push((at, mean(&renderer.measure_gi(&points, false))));
    }
    let gpu = renderer.gpu_timings(true);
    let mut ms: Vec<f64> = (gpu.iter())
        .map(|f| {
            (f.passes.iter())
                .filter(|p| p.name == "gi-probes")
                .flat_map(|p| &p.busy)
                .map(|b| b.1 - b.0)
                .sum()
        })
        .collect();
    let early = ms.iter().take(24).copied().fold(0.0, f64::max);
    let last = ms.split_off(ms.len().saturating_sub(200));
    let timing = format!(
        "{early:.2} at most, {:.2} at rest",
        last.iter().sum::<f64>() / last.len().max(1) as f64
    );
    let a = renderer.measure_gi(&points, false);
    run(&mut renderer, &mut scene, 37);
    let b = renderer.measure_gi(&points, false);
    let exposure =
        1.0 / (px.iter().map(|p| luma(p.truth)).sum::<f32>() / px.len() as f32).max(1e-3);
    let (mut lum, mut col, mut bias, mut flick, mut total, mut worst) =
        (0.0, 0.0, 0.0, 0.0, 0.0, Vec::new());
    for ((p, a), b) in px.iter().zip(&a).zip(&b) {
        let (x, y) = (Vec3::from_slice(a), Vec3::from_slice(b));
        let t = luma(p.truth);
        lum += (luma(x) - t).abs();
        bias += luma(x) - t;
        // The hue alone: both at the reference's brightness.
        let x1 = x * (t / luma(x).max(1e-6));
        col += (x1 - p.truth).abs().element_sum() / 3.0;
        flick += (luma(x) - luma(y)).abs();
        total += t;
        worst.push((luma(x) - t).abs() / t.max(1e-6));
    }
    worst.sort_by(f32::total_cmp);
    let of = |v: f32| 100.0 * v / total.max(1e-9);
    // Over blocks of 16 x 16 pixels, which the reference's noise averages out of.
    let (across, down) = (SIZE.0.div_ceil(16) as usize, SIZE.1.div_ceil(16) as usize);
    let mut blocks = vec![(Vec3::ZERO, Vec3::ZERO); across * down];
    for (i, (p, a)) in px.iter().zip(&a).enumerate() {
        let (x, y) = (i % SIZE.0 as usize, i / SIZE.0 as usize);
        let b = &mut blocks[y / 16 * across + x / 16];
        b.0 += Vec3::from_slice(a);
        b.1 += p.truth;
    }
    let (mut block, mut block_hue) = (0.0, 0.0);
    for (x, t) in &blocks {
        block += (luma(*x) - luma(*t)).abs();
        block_hue += (*x * (luma(*t) / luma(*x).max(1e-6)) - *t)
            .abs()
            .element_sum()
            / 3.0;
    }
    println!(
        "{name:9} {label:12} BLOCKS error {:5.1}%  hue {:5.1}%",
        of(block),
        of(block_hue)
    );
    println!(
        "{name:9} {label:12} error {:5.1}%  bias {:+5.1}%  hue {:5.1}%  p95 {:5.1}%  drift {:4.2}%  mean {:.5}  truth {:.5}  timing {timing:?}",
        of(lum),
        of(bias),
        of(col),
        100.0 * worst[worst.len() * 95 / 100],
        of(flick),
        mean(&a) / px.len() as f32,
        total / px.len() as f32
    );
    // What a ray that meets each pixel's surface reads there.
    let read = renderer.measure_gi(&points, true);
    let (mut lum, mut bias, mut hue, mut sum) = (0.0, 0.0, 0.0, 0.0);
    for (p, a) in px.iter().zip(&read) {
        let truth = p.albedo * (p.direct + p.truth);
        let (x, t) = (Vec3::from_slice(a), luma(truth));
        lum += (luma(x) - t).abs();
        bias += luma(x) - t;
        hue += (x * (t / luma(x).max(1e-6)) - truth).abs().element_sum() / 3.0;
        sum += t;
    }
    let of = |v: f32| 100.0 * v / sum;
    println!(
        "{:22} a ray reads: error {:5.1}%  bias {:+5.1}%  hue {:5.1}%",
        "",
        of(lum),
        of(bias),
        of(hue)
    );
    let end = total;
    let shares: Vec<String> = (seen.iter())
        .map(|s| format!("{}:{:.2}", s.0, s.1 / end))
        .collect();
    println!("{:22} share of the truth by frame {}", "", shares.join(" "));
    let file = |k: &str| format!("{out}/{name}-{k}.ppm");
    let shown = 0.35 * exposure;
    let gi = |v: Vec3| v * shown;
    let full = |p: &Pixel, v: Vec3| {
        let c = p.albedo * (p.direct + v) * shown * 1.2;
        c / (Vec3::ONE + c * 0.6)
    };
    write(
        &file(&format!("{label}-read")),
        px.iter().zip(&read).map(|(_, v)| {
            let c = Vec3::from_slice(v) * shown * 1.2;
            c / (Vec3::ONE + c * 0.6)
        }),
    );
    write(
        &file(&format!("{label}-light")),
        a.iter().map(|v| gi(Vec3::from_slice(v))),
    );
    write(
        &file(&format!("{label}-full")),
        px.iter().zip(&a).map(|(p, v)| full(p, Vec3::from_slice(v))),
    );
    write(&file("truth-light"), px.iter().map(|p| gi(p.truth)));
    write(&file("truth-full"), px.iter().map(|p| full(p, p.truth)));
    // How it follows: every lamp down to a quarter, then back up.
    let settled = mean(&renderer.measure_gi(&points, false));
    for (what, by, goal) in [("down", 0.3f32, settled * 0.3), ("up", 1.0 / 0.3, settled)] {
        let from = mean(&renderer.measure_gi(&points, false));
        for l in &mut scene.lighting.lights {
            l.intensity *= by;
        }
        scene.lighting.light.intensity *= by;
        let mut reached = [0u32; 2];
        let mut before = renderer.measure_gi(&points, false);
        let mut jitter = 0.0f32;
        for f in 1..=2000 {
            run(&mut renderer, &mut scene, 1);
            let now = renderer.measure_gi(&points, false);
            let l = |v: &[f32; 4]| luma(Vec3::from_slice(v));
            let step: f32 = now
                .iter()
                .zip(&before)
                .map(|(a, b)| (l(a) - l(b)).abs())
                .sum();
            // Past the change itself: how much a frame still moves.
            if (17..=64).contains(&f) {
                jitter += 100.0 * step / mean(&now) / 48.0;
            }
            let done = (mean(&now) - from) / (goal - from);
            before = now;
            for (k, share) in [0.5, 0.9].into_iter().enumerate() {
                if done >= share && reached[k] == 0 {
                    reached[k] = f;
                }
            }
            if reached[1] > 0 && f >= 64 {
                break;
            }
        }
        println!(
            "{:22} {what}: half after {} frames, nine tenths after {}; a frame moves {jitter:.2}% of the light",
            "", reached[0], reached[1]
        );
    }
}
