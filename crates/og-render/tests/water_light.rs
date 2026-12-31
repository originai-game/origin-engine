//! What water sends back of the light that enters it (water_light.wgsl),
//! against a path trace of a flat body over a black bed: photons followed
//! through the same absorption, scattering and phase function, refracted
//! and reflected at the surface by Fresnel's equations; that a surface is
//! lit where it lies, not where the water it hides does; that it mirrors
//! as much where only what it reads of the mirror is drawn, a crowd near
//! and far, and an effect.

use glam::{Mat4, Vec2, Vec3};
use og_render::wgpu::{self, util::DeviceExt};
use og_render::{
    Background, BakedClip, Beam, Camera, Crowd, CrowdImpostor, CrowdMember, CrowdPart,
    EffectMaterial, EffectMesh, FxLook, LakeForm, LakeOutline, Material, RenderDesc, RenderScene,
    RenderTarget, Renderer, SkinData, WaterBody, WaterForm, WaterOptics, WaterReflection, shapes,
};

/// Absorption and scattering (1/m), the sun's and the view's cosines from
/// the vertical in the air, the azimuth's cosine between the sun and the way
/// the view goes, the depth (m); then the radiance traced to the eye per
/// unit of the sun's irradiance across its beam, and of the sky's on the
/// level.
const TRACED: [[f32; 8]; 9] = [
    [0.022, 0.002, 0.87, 0.8, 1.0, 10000.0, 1.34e-03, 1.54e-03],
    [0.022, 0.002, 0.87, 0.8, 1.0, 1.5, 9.59e-05, 1.13e-04],
    [0.022, 0.002, 0.35, 0.25, -1.0, 10000.0, 6.21e-04, 1.75e-03],
    [0.108, 0.28, 0.87, 0.8, 1.0, 10000.0, 2.91e-03, 3.09e-03],
    [0.108, 0.28, 0.87, 0.8, 1.0, 1.5, 8.03e-04, 9.07e-04],
    [0.108, 0.28, 0.35, 0.25, -1.0, 10000.0, 1.04e-03, 4.14e-03],
    [0.075, 3.0, 0.87, 0.8, 1.0, 10000.0, 4.80e-02, 5.21e-02],
    [0.075, 3.0, 0.87, 0.8, 1.0, 1.5, 1.82e-02, 2.08e-02],
    [0.075, 3.0, 0.35, 0.25, -1.0, 10000.0, 1.73e-02, 5.94e-02],
];

/// Inside a body lit by a sun at a cosine of 0.6 in the air: absorption and
/// scattering, how much the view rises a metre, the eye's depth (m); then
/// the light scattered on to an endless view that goes the sun's azimuth
/// and one that goes away from it, and the sky's.
const TRACED_WITHIN: [[f32; 8]; 9] = [
    [0.022, 0.002, 0.6, 63.94, 4.40e-03, 1.08e-03, 2.49e-03, 0.0],
    [0.022, 0.002, 0.0, 12.79, 2.78e-03, 2.51e-03, 4.06e-03, 0.0],
    [0.022, 0.002, -0.5, 63.94, 3.64e-04, 3.55e-04, 6.08e-04, 0.0],
    [0.183, 2.4, 0.6, 3.54, 6.66e-02, 2.32e-02, 6.36e-02, 0.0],
    [0.183, 2.4, 0.0, 0.71, 9.52e-02, 2.49e-02, 7.26e-02, 0.0],
    [0.183, 2.4, -0.5, 3.54, 9.30e-03, 7.23e-03, 1.38e-02, 0.0],
    [0.075, 3.0, 0.6, 3.99, 8.75e-02, 5.67e-02, 1.15e-01, 0.0],
    [0.075, 3.0, 0.0, 0.8, 1.58e-01, 6.29e-02, 1.47e-01, 0.0],
    [0.075, 3.0, -0.5, 3.99, 2.81e-02, 2.65e-02, 4.57e-02, 0.0],
];

const ENTRY: &str = "
@group(0) @binding(0) var<storage, read> cases: array<array<f32, 8>>;
@group(0) @binding(1) var<storage, read_write> sent: array<vec4<f32>>;
const PI: f32 = 3.14159265;
fn hg_phase(cos_t: f32, g: f32) -> f32 {
  return (1.0 - g * g) / (4.0 * PI * pow(1.0 + g * g - 2.0 * g * cos_t, 1.5));
}
fn within(c: f32) -> f32 { return sqrt(1.0 - (1.0 - c * c) / (WATER_IOR * WATER_IOR)); }
@compute @workgroup_size(1)
fn send(@builtin(global_invocation_id) id: vec3<u32>) {
  let c = cases[id.x];
  let m = water_light(vec3<f32>(c[0]), vec3<f32>(c[1]));
  let down = within(c[2]);
  let up = within(c[3]);
  let r = water_return(m, up, down, c[5] / up);
  let turn = c[4] * sqrt((1.0 - c[2] * c[2]) * (1.0 - c[3] * c[3])) / (WATER_IOR * WATER_IOR) - down * up;
  let sun = (r.once * water_phase(m, turn) + r.more) * water_entering(c[2], down);
  let sky = water_sky_return(m, up, c[5] / up) / PI;
  sent[id.x] = vec4<f32>(sun.x, sky.x, 0.0, 0.0) * WATER_LEAVING;
}
@compute @workgroup_size(1)
fn send_within(@builtin(global_invocation_id) id: vec3<u32>) {
  let c = cases[id.x];
  let m = water_light(vec3<f32>(c[0]), vec3<f32>(c[1]));
  let path = select(1e5, c[3] / c[2], c[2] > 0.0);
  let sun = water_bent(vec3<f32>(0.8, 0.6, 0.0));
  let r = water_within(m, c[3], c[2], path, sun.y);
  let level = sqrt(1.0 - c[2] * c[2]);
  let enters = water_entering(0.6, sun.y);
  let way = water_way(m, c[3], c[2], path, sun.y);
  let toward = r.once * water_phase_after(m, level * sun.x + c[2] * sun.y, way) + r.more;
  let away = r.once * water_phase_after(m, -level * sun.x + c[2] * sun.y, way) + r.more;
  sent[id.x] = vec4<f32>(toward.x * enters, away.x * enters, water_sky_within(m, c[3], c[2], path).x / PI, 0.0);
}
";

/// What `entry` sends of each of `cases`.
fn sent(entry: &str, cases: &[[f32; 8]]) -> Vec<[f32; 4]> {
    let renderer = og_render::Renderer::new_blocking(&og_render::RenderDesc {
        width: 16,
        height: 16,
        ..Default::default()
    })
    .unwrap();
    let device = renderer.device();
    let source = [
        include_str!("../../og-render-data/shaders/water_light.wgsl"),
        ENTRY,
    ]
    .concat();
    let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("water light"),
        source: wgpu::ShaderSource::Wgsl(source.into()),
    });
    let send = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
        label: None,
        layout: None,
        module: &module,
        entry_point: Some(entry),
        compilation_options: Default::default(),
        cache: None,
    });
    let input = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: None,
        contents: bytemuck::cast_slice(cases),
        usage: wgpu::BufferUsages::STORAGE,
    });
    let size = cases.len() as u64 * 16;
    let buffer = |usage| {
        device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size,
            usage,
            mapped_at_creation: false,
        })
    };
    let output = buffer(wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC);
    let read = buffer(wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ);
    let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: None,
        layout: &send.get_bind_group_layout(0),
        entries: &std::array::from_fn::<_, 2, _>(|i| wgpu::BindGroupEntry {
            binding: i as u32,
            resource: [&input, &output][i].as_entire_binding(),
        }),
    });
    let mut encoder = device.create_command_encoder(&Default::default());
    let mut pass = encoder.begin_compute_pass(&Default::default());
    pass.set_pipeline(&send);
    pass.set_bind_group(0, &group, &[]);
    pass.dispatch_workgroups(cases.len() as u32, 1, 1);
    drop(pass);
    encoder.copy_buffer_to_buffer(&output, 0, &read, 0, size);
    renderer.queue().submit([encoder.finish()]);
    read.slice(..).map_async(wgpu::MapMode::Read, |_| {});
    device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
    let data = read.slice(..).get_mapped_range().unwrap();
    bytemuck::cast_slice(&data).to_vec()
}

fn agree(case: &[f32; 8], sent: &[f32], traced: &[f32], within: f32) {
    for (got, traced) in sent.iter().zip(traced) {
        assert!(
            (got / traced).ln().abs() < within.ln(),
            "{case:?}: {got} sent, {traced} traced"
        );
    }
}

#[test]
#[ignore = "requires GPU"]
fn water_returns_the_light_a_path_trace_does() {
    for (got, case) in sent("send", &TRACED).iter().zip(&TRACED) {
        agree(case, &got[..2], &case[6..], 1.35);
    }
    for (got, case) in sent("send_within", &TRACED_WITHIN)
        .iter()
        .zip(&TRACED_WITHIN)
    {
        agree(case, &got[..3], &case[4..7], 1.8);
    }
}

/// Water under a roof, looked at along its surface, before water in the open
/// 2 m lower: it is as dark whichever of the two is drawn last.
#[test]
#[ignore = "requires GPU"]
fn water_is_lit_as_itself_and_not_as_the_water_behind_it() {
    const SIDE: u32 = 128;
    let shown = |near_first: bool| {
        let mut scene = RenderScene::new();
        scene.frame.camera = Camera {
            position: Vec3::new(0.0, 2.8, 4.0),
            target: Vec3::new(0.0, 2.0, -4.0),
            exposure: og_render::Exposure::Manual { ev: 0.0 },
            ..Default::default()
        };
        scene.lighting.environment.background = Background::Color(Vec3::splat(0.5));
        scene.lighting.light.intensity = 0.0;
        scene.look.post.bloom = None;
        scene.look.post.ssr = None;
        let dull = scene.add_material(Material {
            base_color: [0.1, 0.1, 0.1, 1.0],
            ..Default::default()
        });
        let roof = scene.add_mesh(shapes::cuboid(Vec3::new(40.0, 1.0, 24.0)));
        scene.add_instance(roof, dull, Mat4::from_translation(Vec3::new(0.0, 4.0, 4.0)));
        let lake = |at: Vec3, size: Vec2| WaterBody {
            transform: Mat4::from_translation(at),
            optics: WaterOptics {
                absorption: Vec3::ZERO,
                scattering: Vec3::splat(5.0),
            },
            form: WaterForm::Lake(LakeForm {
                outline: LakeOutline::Rect(size),
                exposure: 0.0,
                seep: 0.0,
            }),
            ..Default::default()
        };
        let near = lake(Vec3::new(0.0, 2.0, 0.0), Vec2::new(30.0, 12.0));
        let far = lake(Vec3::new(0.0, 0.0, -40.0), Vec2::new(80.0, 60.0));
        scene.world.water = if near_first {
            vec![near, far]
        } else {
            vec![far, near]
        };
        let mut renderer = Renderer::new_blocking(&RenderDesc {
            width: SIDE,
            height: SIDE,
            ..Default::default()
        })
        .expect("a GPU adapter");
        for _ in 0..48 {
            scene.frame.tick += 1;
            renderer.render(&scene, &RenderTarget::Offscreen).unwrap();
        }
        renderer.read_offscreen().unwrap().pixels
    };
    let (first, last) = (shown(true), shown(false));
    let row = |image: &[u8], y: u32| image[((y * SIDE + SIDE / 2) * 4 + 1) as usize];
    for y in 0..SIDE {
        let (a, b) = (row(&first, y), row(&last, y));
        assert!(
            a.abs_diff(b) <= 3,
            "row {y}: {a} drawn first, {b} drawn last"
        );
    }
}

/// A lake with a wind on it, partly behind a wall, mirrors the posts on its
/// far shore the same with one planar reflection, of which only what the
/// lake reads is drawn, as with two, the first of which a material may read
/// anywhere.
#[test]
#[ignore = "requires GPU"]
fn a_lake_mirrors_the_same_where_only_what_it_reads_is_drawn() {
    const SIDE: u32 = 256;
    let shown = |mirrors: u32, reflection: WaterReflection| {
        let mut scene = RenderScene::new();
        scene.frame.camera = Camera {
            position: Vec3::new(0.0, 3.0, 9.0),
            target: Vec3::new(0.0, 0.5, -10.0),
            exposure: og_render::Exposure::Manual { ev: 0.0 },
            ..Default::default()
        };
        scene.atmosphere.wind = Some(og_render::Wind::blowing(Vec3::new(0.9, 0.0, 0.4), 5.0));
        scene.lighting.environment.background = Background::Color(Vec3::splat(0.3));
        scene.look.post.bloom = None;
        scene.look.post.ssr = None;
        let post = scene.add_mesh(shapes::cuboid(Vec3::new(0.5, 6.0, 0.5)));
        for i in 0..12 {
            let color = [
                (i % 3) as f32 * 0.5,
                (i % 2) as f32,
                (i % 5) as f32 * 0.25,
                1.0,
            ];
            let paint = scene.add_material(Material {
                base_color: color,
                ..Default::default()
            });
            let at = Vec3::new(i as f32 * 1.4 - 7.7, 3.0, -13.0);
            scene.add_instance(post, paint, Mat4::from_translation(at));
        }
        let dull = scene.add_material(Material::default());
        let wall = scene.add_mesh(shapes::cuboid(Vec3::new(3.0, 3.0, 0.3)));
        scene.add_instance(wall, dull, Mat4::from_translation(Vec3::new(2.5, 1.0, 3.0)));
        scene.world.water = vec![WaterBody {
            transform: Mat4::from_translation(Vec3::new(0.0, 0.0, -4.0)),
            reflection,
            form: WaterForm::Lake(LakeForm {
                outline: LakeOutline::Rect(Vec2::new(12.0, 14.0)),
                exposure: 1.0,
                seep: 0.0,
            }),
            ..Default::default()
        }];
        let mut renderer = Renderer::new_blocking(&RenderDesc {
            width: SIDE,
            height: SIDE,
            planar_reflections: mirrors,
            ..Default::default()
        })
        .expect("a GPU adapter");
        for _ in 0..48 {
            scene.frame.tick += 1;
            renderer.render(&scene, &RenderTarget::Offscreen).unwrap();
        }
        renderer.read_offscreen().unwrap().pixels
    };
    let differ = |a: &[u8], b: &[u8], by: u8| {
        a.iter()
            .zip(b)
            .filter(|(a, b)| a.abs_diff(**b) > by)
            .count()
    };
    let whole = shown(2, WaterReflection::Planar);
    let cut = shown(1, WaterReflection::Planar);
    assert_eq!(differ(&whole, &cut, 1), 0, "bytes that differ");
    let without = shown(1, WaterReflection::Auto);
    let mirrored = differ(&whole, &without, 8);
    assert!(mirrored > 2000, "the mirror shows in {mirrored} bytes");
}

/// A calm lake mirrors a wall with the decals that lie on it, each where it
/// lies, whatever decals out of its sight the scene has before them.
#[test]
#[ignore = "requires GPU"]
fn a_lake_mirrors_the_decals_on_a_wall() {
    const SIDE: u32 = 256;
    let mut scene = RenderScene::new();
    scene.frame.camera = Camera {
        position: Vec3::new(0.0, 3.0, 9.0),
        target: Vec3::new(0.0, 3.0, 0.0),
        projection: og_render::Projection::Perspective {
            fov_y_degrees: 60.0,
        },
        exposure: og_render::Exposure::Manual { ev: 0.0 },
        ..Default::default()
    };
    scene.lighting.environment.background = Background::Color(Vec3::splat(0.3));
    scene.look.post.bloom = None;
    scene.look.post.ssr = None;
    let grey = scene.add_material(Material::default());
    let wall = scene.add_mesh(shapes::cuboid(Vec3::new(14.0, 6.0, 0.4)));
    scene.add_instance(
        wall,
        grey,
        Mat4::from_translation(Vec3::new(0.0, 3.0, -13.0)),
    );
    let decal = |at: Vec3, color: [f32; 4]| og_render::Decal {
        transform: Mat4::from_translation(at) * Mat4::from_scale(Vec3::new(3.0, 3.0, 1.0)),
        color,
        ..Default::default()
    };
    // Behind the eye, so that the records on the wall are not the first.
    let mut decals: Vec<_> = (0..40)
        .map(|i| decal(Vec3::new(i as f32, 3.0, 60.0), [0.0, 0.0, 1.0, 1.0]))
        .collect();
    decals.push(decal(Vec3::new(-4.0, 3.0, -12.8), [1.0, 0.0, 0.0, 1.0]));
    decals.push(decal(Vec3::new(4.0, 3.0, -12.8), [0.0, 1.0, 0.0, 1.0]));
    scene.effects.decals = decals;
    scene.world.water = vec![WaterBody {
        transform: Mat4::from_translation(Vec3::new(0.0, 0.0, -4.0)),
        reflection: WaterReflection::Planar,
        form: WaterForm::Lake(LakeForm {
            outline: LakeOutline::Rect(Vec2::new(16.0, 14.0)),
            exposure: 0.0,
            seep: 0.0,
        }),
        ..Default::default()
    }];
    let mut renderer = Renderer::new_blocking(&RenderDesc {
        width: SIDE,
        height: SIDE,
        ..Default::default()
    })
    .expect("a GPU adapter");
    for _ in 0..48 {
        scene.frame.tick += 1;
        renderer.render(&scene, &RenderTarget::Offscreen).unwrap();
    }
    let image = renderer.read_offscreen().unwrap().pixels;
    // The pixel of a point of the wall's face, seen level along -z.
    let pixel = |x: f32, y: f32| {
        let reach = (9.0 + 12.8) * 30f32.to_radians().tan();
        let at = |v: f32| ((v * 0.5 + 0.5) * SIDE as f32) as u32;
        let i = ((at((3.0 - y) / reach) * SIDE + at(x / reach)) * 4) as usize;
        [0, 1, 2].map(|c| i32::from(image[i + c]))
    };
    for y in [3.0, -3.0] {
        let ([r, g, b], [gr, gg, gb]) = (pixel(-4.0, y), pixel(4.0, y));
        assert!(r > g + 20 && r > b + 20, "red at {y}: {r} {g} {b}");
        assert!(gg > gr + 20 && gg > gb + 20, "green at {y}: {gr} {gg} {gb}");
        let [r, g, _] = pixel(0.0, y);
        assert!((r - g).abs() < 20, "bare wall at {y}: {r} {g}");
    }
}

/// A calm lake mirrors a glowing effect that leans into it, but only the half
/// that stands out of the water.
#[test]
#[ignore = "requires GPU"]
fn a_lake_mirrors_an_effect_down_to_the_water() {
    const SIDE: u32 = 256;
    // A mesh, a beam, or neither.
    let shown = |mesh: bool, beam: bool| {
        let mut scene = RenderScene::new();
        scene.frame.camera = Camera {
            position: Vec3::new(0.0, 3.0, 9.0),
            target: Vec3::new(0.0, 3.0, 0.0),
            projection: og_render::Projection::Perspective {
                fov_y_degrees: 60.0,
            },
            exposure: og_render::Exposure::Manual { ev: 0.0 },
            ..Default::default()
        };
        scene.lighting.environment.background = Background::Color(Vec3::splat(0.1));
        scene.look.post.bloom = None;
        scene.look.post.ssr = None;
        // Its left end is over the water, its right end as deep under it.
        let lean = Mat4::from_translation(Vec3::new(0.0, 0.0, -6.0))
            * Mat4::from_rotation_z(-std::f32::consts::FRAC_PI_4);
        let color = [8.0, 0.0, 0.0, 1.0];
        if beam {
            scene.effects.beams.push(Beam {
                start: lean.transform_point3(-3.0 * Vec3::X),
                end: lean.transform_point3(3.0 * Vec3::X),
                width: 0.8,
                color,
                ..Default::default()
            });
        }
        if mesh {
            let bar = scene.add_mesh(shapes::cuboid(Vec3::new(6.0, 0.8, 0.8)));
            let material = scene.add_effect_material(EffectMaterial::default());
            scene.effects.effect_meshes.push(EffectMesh {
                id: 1,
                mesh: bar,
                material,
                transform: lean,
                life: 0.5,
                seed: 1,
                color,
                look: FxLook::Emissive {
                    opacity: 0.0,
                    exposure_weight: 1.0,
                },
                layers: 1,
                hue: 0.0,
                facing: Default::default(),
                layer: None,
                time: None,
                dress: None,
            });
        }
        // Far enough that the sunk half, were it mirrored, would lie on it.
        scene.world.water = vec![WaterBody {
            transform: Mat4::from_translation(Vec3::new(0.0, 0.0, -21.0)),
            reflection: WaterReflection::Planar,
            form: WaterForm::Lake(LakeForm {
                outline: LakeOutline::Rect(Vec2::new(40.0, 48.0)),
                exposure: 0.0,
                seep: 0.0,
            }),
            ..Default::default()
        }];
        let mut renderer = Renderer::new_blocking(&RenderDesc {
            width: SIDE,
            height: SIDE,
            ..Default::default()
        })
        .expect("a GPU adapter");
        for _ in 0..48 {
            scene.frame.tick += 1;
            renderer.render(&scene, &RenderTarget::Offscreen).unwrap();
        }
        renderer.read_offscreen().unwrap().pixels
    };
    let without = shown(false, false);
    for (name, with) in [("mesh", shown(true, false)), ("beam", shown(false, true))] {
        // How much red it adds at a point of its plane, seen level along -z.
        let red = |x: f32, y: f32| {
            let reach = (9.0 + 6.0) * 30f32.to_radians().tan();
            let at = |v: f32| ((v * 0.5 + 0.5) * SIDE as f32) as u32;
            let i = ((at((3.0 - y) / reach) * SIDE + at(x / reach)) * 4) as usize;
            i32::from(with[i]) - i32::from(without[i])
        };
        let (itself, mirrored, sunk) = (red(-1.3, 1.3), red(-1.3, -1.3), red(1.3, 1.3));
        println!(
            "{name}: {itself} itself, {mirrored} mirrored, {sunk} where the sunk half would be"
        );
        assert!(itself > 60, "the {name} itself: {itself}");
        assert!(mirrored > 30, "the {name}'s mirror image: {mirrored}");
        assert!(
            sunk.abs() < 8,
            "the {name}'s sunk half in the mirror: {sunk}"
        );
    }
}

/// A board in the trough of a swell, far below the sea's rest level: the
/// waves focus the sun on it under the water, and not once it is dry.
#[test]
#[ignore = "requires GPU"]
fn a_board_dry_in_a_trough_has_no_caustics() {
    use og_env::ocean::{Ocean, SeaState, Swell};
    const SIDE: u32 = 128;
    const RATE: f32 = 60.0;
    let state = SeaState {
        wind: Vec2::new(0.0, 4.0),
        fetch: 20000.0,
        swell: Some(Swell {
            direction: Vec2::Y,
            height: 6.0,
            period: 11.0,
        }),
        choppiness: 0.8,
    };
    let sea = Ocean::of(&state).unwrap();
    let height = |tick: u64| sea.height(glam::DVec2::ZERO, tick as f64 / f64::from(RATE));
    let tick = (600..3600)
        .min_by(|&a, &b| height(a).total_cmp(&height(b)))
        .unwrap();
    assert!(height(tick) < -2.0);
    let shown = |over: f32, caustics: f32| {
        let mut scene = RenderScene::new();
        scene.frame.tick = tick;
        scene.frame.tick_rate = RATE;
        let top = height(tick) + over;
        scene.frame.camera = Camera {
            position: Vec3::new(0.0, top + 6.0, 0.1),
            target: Vec3::new(0.0, top, 0.0),
            exposure: og_render::Exposure::Manual { ev: 0.0 },
            ..Default::default()
        };
        scene.look.post.bloom = None;
        scene.look.post.ssr = None;
        let dull = scene.add_material(Material {
            base_color: [0.2, 0.2, 0.2, 1.0],
            ..Default::default()
        });
        let board = scene.add_mesh(shapes::cuboid(Vec3::new(6.0, 0.2, 6.0)));
        let at = Vec3::new(0.0, top - 0.1, 0.0);
        scene.add_instance(board, dull, Mat4::from_translation(at));
        scene.world.water = vec![WaterBody {
            optics: WaterOptics {
                absorption: Vec3::splat(0.02),
                scattering: Vec3::splat(0.01),
            },
            caustics,
            form: WaterForm::Sea(og_render::SeaForm {
                state,
                endless: true,
                size: Vec2::ZERO,
                shore: None,
                mist: 1.0,
            }),
            ..Default::default()
        }];
        let mut renderer = Renderer::new_blocking(&RenderDesc {
            width: SIDE,
            height: SIDE,
            ..Default::default()
        })
        .expect("a GPU adapter");
        for _ in 0..8 {
            renderer.render(&scene, &RenderTarget::Offscreen).unwrap();
        }
        renderer.read_offscreen().unwrap().pixels
    };
    // The most the caustics change of the board's middle.
    let lit = |over: f32| {
        let (with, without) = (shown(over, 1.0), shown(over, 0.0));
        let middle = SIDE / 4..3 * SIDE / 4;
        middle
            .clone()
            .flat_map(|y| {
                middle
                    .clone()
                    .map(move |x| ((y * SIDE + x) * 4 + 1) as usize)
            })
            .map(|i| with[i].abs_diff(without[i]))
            .max()
            .unwrap()
    };
    let (under, dry) = (lit(-1.0), lit(0.8));
    assert!(under > 20, "under the water: {under}");
    assert!(dry <= 2, "out of it: {dry}");
}

/// A river crossing its rectangle's corners to a fall: its waves focus the
/// sun on its bed, and not on the bank lower than it nor on the rock behind
/// the fall, under the lip and out of the water.
#[test]
#[ignore = "requires GPU"]
fn the_dry_rock_by_a_rivers_fall_has_no_caustics() {
    const SIDE: u32 = 128;
    let course = std::sync::Arc::new(
        og_env::river::River::new(
            &[
                Vec3::new(-40.0, 30.0, -40.0),
                Vec3::new(0.0, 30.0, 0.0),
                Vec3::new(0.1, 0.0, 0.1),
                Vec3::new(40.0, 0.0, 40.0),
            ],
            4.0,
            1.5,
        )
        .unwrap(),
    );
    let shown = |top: Vec3, eye: Vec3, caustics: f32| {
        let mut scene = RenderScene::new();
        scene.frame.camera = Camera {
            position: top + eye,
            target: top,
            exposure: og_render::Exposure::Manual { ev: 0.0 },
            ..Default::default()
        };
        scene.look.post.bloom = None;
        scene.look.post.ssr = None;
        let dull = scene.add_material(Material {
            base_color: [0.2, 0.2, 0.2, 1.0],
            ..Default::default()
        });
        let board = scene.add_mesh(shapes::cuboid(Vec3::new(1.2, 0.2, 1.2)));
        scene.add_instance(board, dull, Mat4::from_translation(top - Vec3::Y * 0.1));
        scene.world.water = vec![WaterBody {
            optics: WaterOptics {
                absorption: Vec3::splat(0.02),
                scattering: Vec3::splat(0.01),
            },
            caustics,
            form: WaterForm::River(og_render::RiverForm {
                course: course.clone(),
                mist: 0.0,
                fluids: Vec::new(),
                air: Vec::new(),
            }),
            ..Default::default()
        }];
        let mut renderer = Renderer::new_blocking(&RenderDesc {
            width: SIDE,
            height: SIDE,
            ..Default::default()
        })
        .expect("a GPU adapter");
        for _ in 0..8 {
            renderer.render(&scene, &RenderTarget::Offscreen).unwrap();
        }
        renderer.read_offscreen().unwrap().pixels
    };
    // The most the caustics change of the board, in the middle of the view.
    let lit = |top: Vec3, eye: Vec3| {
        let (with, without) = (shown(top, eye, 1.0), shown(top, eye, 0.0));
        let near = |i: u32| (3 * SIDE / 8..5 * SIDE / 8).contains(&i);
        (0..SIDE * SIDE)
            .filter(|i| near(i % SIDE) && near(i / SIDE))
            .map(|i| with[(4 * i + 1) as usize].abs_diff(without[(4 * i + 1) as usize]))
            .max()
            .unwrap()
    };
    let above = Vec3::new(0.0, 3.0, 0.1);
    let bed = lit(Vec3::new(-10.0, 29.0, -10.0), above);
    let bank = lit(Vec3::new(-6.0, 29.0, -16.0), above);
    // From beside the fall, behind its water.
    let wall = lit(Vec3::new(0.2, 27.5, 0.2), Vec3::new(2.5, 1.8, -2.5));
    assert!(bed > 20, "under the water: {bed}");
    assert!(bank <= 2, "beside it: {bank}");
    assert!(wall <= 2, "under its lip: {wall}");
}

/// Each of two lakes mirrors the crowd on its far shore, its members drawn
/// as meshes or, far off, as their cards.
#[test]
#[ignore = "requires GPU"]
fn each_lake_mirrors_a_crowd_near_and_far() {
    const SIDE: u32 = 256;
    let shown = |crowd: Option<f32>| {
        let mut scene = RenderScene::new();
        scene.frame.camera = Camera {
            position: Vec3::new(0.0, 2.0, 9.0),
            target: Vec3::new(0.0, 0.5, -10.0),
            exposure: og_render::Exposure::Manual { ev: 0.0 },
            ..Default::default()
        };
        scene.lighting.environment.background = Background::Color(Vec3::splat(0.3));
        scene.lighting.light.cast_shadows = false;
        scene.look.post.bloom = None;
        scene.look.post.ssr = None;
        if let Some(lod_bias) = crowd {
            let man = shapes::cuboid(Vec3::new(0.6, 2.0, 0.6));
            let skin = SkinData {
                joints: vec![[0; 4]; man.vertices.len()],
                weights: vec![[1.0, 0.0, 0.0, 0.0]; man.vertices.len()],
            };
            let man = scene.add_skinned_mesh(man, skin);
            let red = scene.add_material(Material {
                base_color: [1.0, 0.05, 0.05, 1.0],
                ..Default::default()
            });
            let mut still = BakedClip {
                joints: 1,
                ..Default::default()
            };
            still.frames = [Mat4::IDENTITY; 2].into();
            scene.objects.baked_clips.push(still);
            scene.objects.crowds.push(Crowd {
                parts: vec![CrowdPart {
                    levels: vec![man],
                    material: red,
                    level_materials: Vec::new(),
                }],
                radius: 1.1,
                lod_bias,
                impostor: Some(CrowdImpostor::default()),
                members: (0..12)
                    .map(|i| Vec3::new(i as f32 * 1.4 - 7.7, 1.5, -12.0))
                    .map(|at| CrowdMember::new(Mat4::from_translation(at), 0, 0.0))
                    .collect(),
                ..Default::default()
            });
        }
        let mut calm = LakeForm {
            outline: LakeOutline::Rect(Vec2::new(9.0, 14.0)),
            ..Default::default()
        };
        calm.exposure = 0.0;
        let lake = |x: f32, y: f32| WaterBody {
            transform: Mat4::from_translation(Vec3::new(x, y, -4.0)),
            reflection: WaterReflection::Planar,
            form: WaterForm::Lake(calm.clone()),
            ..Default::default()
        };
        scene.world.water = vec![lake(-5.0, 0.0), lake(5.0, 0.2)];
        let mut renderer = Renderer::new_blocking(&RenderDesc {
            width: SIDE,
            height: SIDE,
            planar_reflections: 2,
            ..Default::default()
        })
        .expect("a GPU adapter");
        for _ in 0..48 {
            scene.frame.tick += 1;
            renderer.render(&scene, &RenderTarget::Offscreen).unwrap();
        }
        renderer.read_offscreen().unwrap().pixels
    };
    let without = shown(None);
    // A bias draws them as if near, or as if far.
    for (drawn, lod_bias) in [("meshes", 1e4), ("cards", 1e-4)] {
        let with = shown(Some(lod_bias));
        // The water starts below the men's feet.
        for (lake, columns) in [("left", 0..SIDE / 2 - 8), ("right", SIDE / 2 + 8..SIDE)] {
            let mirrored = (SIDE * 9 / 16..SIDE)
                .flat_map(|y| columns.clone().map(move |x| ((y * SIDE + x) * 4) as usize))
                .filter(|&i| with[i].abs_diff(without[i]) > 8)
                .count();
            assert!(
                mirrored > 200,
                "{drawn} in the {lake} lake: {mirrored} pixels"
            );
        }
    }
}
