//! A 3D fluid drawn over a body of water: what it refracts is the water's
//! surface, not the bed the water itself is seen through onto.

use glam::{Mat4, Vec3};
use og_render::{
    Antialias, Camera, Fluid3d, MainSplitInputs, MainSplitPlan, Material, ReflectionProbe,
    RenderDesc, RenderScene, RenderTarget, Renderer, WaterBody, WaterOptics, shapes,
};

const SIZE: u32 = 128;

/// A glowing red bed two metres under the level, seen from above at a slant.
fn bed() -> RenderScene {
    let mut scene = RenderScene::new();
    let slab = scene.add_mesh(shapes::cuboid(Vec3::new(40.0, 0.2, 40.0)));
    let red = scene.add_material(Material {
        base_color: [0.0, 0.0, 0.0, 1.0],
        emissive: [4.0, 0.0, 0.0],
        ..Default::default()
    });
    scene.add_instance(slab, red, Mat4::from_translation(Vec3::Y * -2.0));
    scene.frame.camera = Camera {
        position: Vec3::new(0.0, 4.0, 4.0),
        target: Vec3::new(0.0, 0.3, 0.0),
        ..Default::default()
    };
    scene
}

/// Water nothing under it is seen through.
fn murky() -> WaterBody {
    WaterBody {
        optics: WaterOptics {
            absorption: Vec3::splat(20.0),
            scattering: Vec3::splat(0.1),
        },
        ..Default::default()
    }
}

/// A clear blob of fluid standing clear of the water.
fn blob() -> Fluid3d {
    let mut particles = Vec::new();
    for x in -4..=4 {
        for y in 0..4 {
            for z in -4..=4 {
                particles.push(Vec3::new(x as f32, y as f32 + 2.0, z as f32) * 0.12);
            }
        }
    }
    Fluid3d {
        particles: particles.into(),
        opacity: 0.02,
        ..Default::default()
    }
}

fn scene(water: bool, fluid: bool, probe: bool) -> RenderScene {
    let mut scene = bed();
    if water {
        scene.world.water.push(murky());
    }
    if fluid {
        scene.world.fluids_3d.push(blob());
    }
    if probe {
        let mut p = ReflectionProbe::new(1, Vec3::Y * 2.0, Vec3::splat(12.0));
        p.resolution = 64;
        scene.lighting.reflection_probes.push(p);
        let ball = scene.add_mesh(shapes::sphere(24, 16));
        let mirror = scene.add_material(Material {
            metallic: 1.0,
            roughness: 0.0,
            ..Default::default()
        });
        scene.add_instance(
            ball,
            mirror,
            Mat4::from_translation(Vec3::new(1.6, 1.0, 0.0)),
        );
    }
    scene
}

/// The image after a few frames, and how many times the main pass was opened.
fn draw(antialias: Antialias, scene: &mut RenderScene) -> (Vec<u8>, u16) {
    let mut renderer = Renderer::new_blocking(&RenderDesc {
        width: SIZE,
        height: SIZE,
        antialias,
        ..Default::default()
    })
    .expect("a GPU adapter");
    let mut splits = 0;
    for tick in 1..=3 {
        scene.frame.tick = tick;
        splits = renderer
            .render(scene, &RenderTarget::Offscreen)
            .expect("renders")
            .main_pass_splits;
    }
    (
        renderer.read_offscreen().expect("reads back").pixels,
        splits,
    )
}

/// How much redder than blue the image's middle is.
fn red(pixels: &[u8]) -> i32 {
    let mut sum = 0;
    for y in SIZE / 2 - 4..SIZE / 2 + 4 {
        for x in SIZE / 2 - 4..SIZE / 2 + 4 {
            let at = ((y * SIZE + x) * 4) as usize;
            sum += i32::from(pixels[at]) - i32::from(pixels[at + 2]);
        }
    }
    sum / 64
}

#[test]
#[ignore = "requires GPU"]
fn a_fluid_over_water_shows_the_water_and_not_its_bed() {
    for antialias in [Antialias::Off, Antialias::Msaa4] {
        let (bare, over_bed) = draw(antialias, &mut scene(false, true, false));
        let (wet, over_water) = draw(antialias, &mut scene(true, true, false));
        assert!(
            red(&bare) > 100,
            "{antialias:?}: the bed shows through the fluid"
        );
        assert!(
            red(&wet) < 20,
            "{antialias:?}: {} of the bed shows",
            red(&wet)
        );
        for (water, opened) in [(false, over_bed), (true, over_water)] {
            let plan = MainSplitPlan::plan(MainSplitInputs {
                samples: 1,
                post_opaque_copy: true,
                has_water: water,
                has_fluid: true,
                fog_needs_depth_resolve: true,
                ..Default::default()
            });
            assert_eq!(opened, plan.split_count(), "{antialias:?}, water: {water}");
        }
    }
}

#[test]
#[ignore = "requires GPU"]
fn tmp_dump() {
    for fluid in [false, true] {
        for antialias in [Antialias::Off, Antialias::Msaa4] {
            let mut s = scene(false, fluid, false);
            let points = [
                Vec3::new(0.0, 2.5, -6.0),
                Vec3::new(0.0, 2.4, -0.5),
                Vec3::new(0.0, 0.0, 0.0),
                Vec3::new(0.0, -0.1, 12.0),
            ];
            s.world.water.push(WaterBody {
                form: og_render::WaterForm::River(og_render::RiverForm {
                    course: std::sync::Arc::new(
                        og_env::river::River::new(&points, 4.0, 1.0).unwrap(),
                    ),
                    mist: 0.0,
                }),
                ..Default::default()
            });
            s.frame.camera.position = Vec3::new(2.0, 2.2, 6.0);
            s.frame.camera.target = Vec3::new(0.0, 1.0, 0.0);
            let (px, splits) = draw(antialias, &mut s);
            let mut h = 0xcbf29ce484222325u64;
            for b in &px {
                h = (h ^ u64::from(*b)).wrapping_mul(0x100000001b3);
            }
            println!("DUMP curtain {antialias:?} fluid={fluid} {h:016x} splits={splits}");
            if let Ok(dir) = std::env::var("DUMP_DIR") {
                std::fs::write(format!("{dir}/curtain-{antialias:?}-{fluid}.rgba"), &px).unwrap();
            }
        }
    }
    for antialias in [Antialias::Off, Antialias::Msaa4, Antialias::Taa] {
        for (water, fluid) in [(true, false), (false, true), (true, true)] {
            for probe in [false, true] {
                let (px, splits) = draw(antialias, &mut scene(water, fluid, probe));
                let mut h = 0xcbf29ce484222325u64;
                for b in &px {
                    h = (h ^ u64::from(*b)).wrapping_mul(0x100000001b3);
                }
                println!(
                    "DUMP {antialias:?} water={water} fluid={fluid} probe={probe} {h:016x} splits={splits} red={}",
                    red(&px)
                );
                if let Ok(dir) = std::env::var("DUMP_DIR") {
                    std::fs::write(
                        format!("{dir}/{antialias:?}-{water}-{fluid}-{probe}.rgba"),
                        &px,
                    )
                    .unwrap();
                }
            }
        }
    }
}
