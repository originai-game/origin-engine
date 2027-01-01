//! A 3D fluid or a pane of glass drawn over a body of water: what it refracts
//! is the water's surface, not the bed the water itself is seen through onto.

use glam::{Mat4, Vec3};
use og_render::{
    Antialias, Camera, Fluid3d, Fog, MainSplitInputs, MainSplitPlan, Material, MaterialShader,
    RenderDesc, RenderScene, RenderTarget, Renderer, ShaderMode, StandardMaterial, Transparency,
    WaterBody, WaterOptics, shapes,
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

/// The bed, with or without water over it.
fn scene(water: bool) -> RenderScene {
    let mut scene = bed();
    if water {
        scene.world.water.push(murky());
    }
    scene
}

/// [`scene`] with the blob over it.
fn under_fluid(water: bool) -> RenderScene {
    let mut scene = scene(water);
    scene.world.fluids_3d.push(blob());
    scene
}

/// [`scene`] seen through a pane of clear glass that fills the view.
fn under_glass(water: bool) -> RenderScene {
    let mut scene = scene(water);
    add_pane(&mut scene, 1.5);
    scene
}

fn add_pane(scene: &mut RenderScene, ior: f32) {
    let pane = scene.add_mesh(shapes::cuboid(Vec3::new(8.0, 0.02, 8.0)));
    let clear = scene.add_standard_material(StandardMaterial {
        roughness: 0.0,
        transmission: 1.0,
        ior,
        ..Default::default()
    });
    scene.add_instance(pane, clear, Mat4::from_translation(Vec3::Y * 2.0));
}

/// The image after a few frames, and how many times the main pass was opened.
fn draw(antialias: Antialias, scene: &mut RenderScene) -> (Vec<u8>, u16) {
    draw_as(antialias, Transparency::default(), scene)
}

fn draw_as(
    antialias: Antialias,
    transparency: Transparency,
    scene: &mut RenderScene,
) -> (Vec<u8>, u16) {
    let mut renderer = Renderer::new_blocking(&RenderDesc {
        width: SIZE,
        height: SIZE,
        antialias,
        transparency,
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
        let (bare, over_bed) = draw(antialias, &mut under_fluid(false));
        let (wet, over_water) = draw(antialias, &mut under_fluid(true));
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
fn glass_over_water_shows_the_water_and_not_its_bed() {
    for antialias in [Antialias::Off, Antialias::Msaa4] {
        let (bare, _) = draw(antialias, &mut under_glass(false));
        let (wet, opened) = draw(antialias, &mut under_glass(true));
        assert!(
            red(&bare) > 100,
            "{antialias:?}: the bed shows through the glass"
        );
        assert!(
            red(&wet) < 20,
            "{antialias:?}: {} of the bed shows",
            red(&wet)
        );
        let plan = MainSplitPlan::plan(MainSplitInputs {
            samples: 1,
            post_opaque_copy: true,
            has_water: true,
            has_lit_blended: true,
            has_waiting_glass: true,
            ..Default::default()
        });
        assert_eq!(opened, plan.split_count(), "{antialias:?}");
    }
}

#[test]
#[ignore = "requires GPU"]
fn glass_that_bends_nothing_changes_nothing_in_fog() {
    for water in [false, true] {
        let foggy = || {
            let mut scene = scene(water);
            scene.atmosphere.fog = Some(Fog {
                density: 0.1,
                ..Default::default()
            });
            scene
        };
        let (mut open, mut glazed) = (foggy(), foggy());
        add_pane(&mut glazed, 1.0);
        let middle = |scene: &mut RenderScene| {
            let (pixels, _) = draw(Antialias::Off, scene);
            let at = ((SIZE / 2 * SIZE + SIZE / 2) * 4) as usize;
            [pixels[at], pixels[at + 1], pixels[at + 2]].map(i32::from)
        };
        let (seen, through) = (middle(&mut open), middle(&mut glazed));
        assert!(
            seen.iter().zip(through).all(|(a, b)| (a - b).abs() <= 6),
            "water {water}: {seen:?}, through glass {through:?}"
        );
    }
}

/// A blended sheet that runs through a pane is drawn once behind it and once
/// before it, each pixel in one of the two: through a pane that bends nothing
/// it looks as it does with none.
#[test]
#[ignore = "requires GPU"]
fn a_blended_sheet_through_glass_is_whole() {
    let sheet = |kind: &str, glazed: bool| {
        let mut scene = bed();
        let slab = scene.add_mesh(shapes::cuboid(Vec3::new(3.0, 0.01, 3.0)));
        let blue = scene.add_standard_material(StandardMaterial {
            color: Vec3::new(0.05, 0.1, 0.9),
            opacity: 0.6,
            transparent: 1,
            clearcoat: f32::from(u8::from(kind == "physical")),
            ..Default::default()
        });
        let mode = match kind {
            "hooks" => Some((
                ShaderMode::Hooks,
                "fn surface_color(h: Hook, p: Params, c: vec4<f32>) -> vec4<f32> { return c; }",
            )),
            "full" => Some((
                ShaderMode::Full { lit: true },
                "fn fragment(f: FragmentInput, p: Params) -> SurfaceOutput { return standard_surface(f); }",
            )),
            _ => None,
        };
        if let Some((mode, code)) = mode {
            let shader = scene.add_shader(MaterialShader {
                name: kind.into(),
                code: code.into(),
                params: Vec::new(),
                mode,
            });
            assert!(scene.set_material_shader(blue, Some(shader)));
        }
        let through = Mat4::from_translation(Vec3::Y * 2.0) * Mat4::from_rotation_x(0.5);
        scene.add_instance(slab, blue, through);
        if glazed {
            add_pane(&mut scene, 1.0);
        }
        scene
    };
    // The pixels that look otherwise.
    let apart = |a: &[u8], b: &[u8]| {
        let pixels = a.chunks(4).zip(b.chunks(4));
        pixels
            .filter(|(a, b)| a.iter().zip(*b).any(|(a, b)| a.abs_diff(*b) > 12))
            .count()
    };
    for kind in ["lit", "physical", "hooks", "full"] {
        for transparency in [Transparency::Weighted, Transparency::LinkedList] {
            for antialias in [Antialias::Off, Antialias::Msaa4] {
                let what = format!("{kind}, {transparency:?}, {antialias:?}");
                let draw = |mut scene| draw_as(antialias, transparency, &mut scene).0;
                let (open, glazed) = (draw(sheet(kind, false)), draw(sheet(kind, true)));
                let shown = apart(&open, &draw(bed()));
                assert!(shown > 2000, "{what}: {shown} pixels of the sheet");
                let lost = apart(&open, &glazed);
                println!("{what}: {shown} pixels of the sheet, {lost} otherwise through the pane");
                assert!(
                    lost < shown / 20,
                    "{what}: {lost} pixels are not as without the pane"
                );
            }
        }
    }
}
