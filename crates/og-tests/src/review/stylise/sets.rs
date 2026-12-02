//! The sets the stylisation scenes are drawn over, each a place a stylised
//! game would show: a cel-shaded market corner ([`toon_square`]) and a curio
//! seller's table of physical materials ([`curio_stall`]); and the helpers
//! that give a set one look.

use glam::{Mat4, Vec3};
use og_render::{Camera, ColorSpace, RenderScene, StandardMaterial, shapes};

/// Every material of `scene` so far, changed by `f` (a set given one look:
/// toon, clay).
pub(super) fn restyle_all(scene: &mut RenderScene, f: impl Fn(&mut StandardMaterial)) {
    for h in scene.material_handles() {
        let mut m = *scene.standard_material(h).expect("a live material");
        f(&mut m);
        scene.set_standard_material(h, m);
    }
}

/// The kit prop `name`, its materials changed by `f`.
pub(super) fn prop_styled(
    scene: &mut RenderScene,
    name: &str,
    f: impl Fn(&mut StandardMaterial),
) -> crate::stage::kit::Prop {
    let p = crate::stage::kit::prop(scene, name);
    for &(_, h) in p.parts() {
        let mut m = *scene.standard_material(h).expect("a kit material");
        f(&mut m);
        scene.set_standard_material(h, m);
    }
    p
}

/// A cel-shaded corner of the old town's market square on a bright
/// afternoon. Every material is toon through a four-band ramp with a rim
/// and a hull outline; the trickster is half gone through a glowing
/// dissolve, as when it teleports, a barrel by the stall flashes white
/// from a hit, and a gold ring pickup turns over the setts. A screen
/// outline finishes the look.
pub(super) fn toon_square() -> Result<RenderScene, String> {
    use crate::lighting_scenes::{market_square, wares};
    let mut scene = RenderScene::new();
    market_square(&mut scene);
    wares(&mut scene, Vec3::new(4.2, 0.0, -1.5), -0.5);
    wares(&mut scene, Vec3::new(-9.0, 0.0, -11.0), 0.4);
    let lamp = crate::stage::kit::prop(&mut scene, "streetlamp");
    lamp.place(&mut scene, Vec3::new(-4.6, 0.0, -2.5), 0.4, 4.2);
    lamp.place(&mut scene, Vec3::new(9.0, 0.0, -14.0), 0.0, 4.2);
    let barrel = crate::stage::kit::prop(&mut scene, "winebarrel");
    barrel.place(&mut scene, Vec3::new(1.4, 0.0, 2.2), 0.7, 1.0);
    let ramp = crate::fx_scenes::ramp_texture(&mut scene);
    let outline = Vec3::new(0.05, 0.04, 0.08);
    restyle_all(&mut scene, |m| {
        m.toon = 1;
        m.gradientMap = ramp.slot();
        m.rimColor = Vec3::new(1.0, 0.95, 0.9);
        m.rimIntensity = 0.35;
        m.rimPower = 3.5;
        m.outlineColor = outline;
        m.outlineWidth = 2.0;
    });
    // The hit barrel: the same toon, flashed.
    let flashed = prop_styled(&mut scene, "winebarrel", |m| {
        m.toon = 1;
        m.gradientMap = ramp.slot();
        m.outlineColor = outline;
        m.outlineWidth = 3.0;
        m.flash = 0.65;
        m.flashColor = Vec3::ONE;
    });
    flashed.place(&mut scene, Vec3::new(2.5, 0.0, 1.4), -0.4, 1.0);
    // The ring pickup, upright and a little turned.
    let ring = scene.add_mesh(crate::fx_scenes::torus(0.45, 0.12, 64, 24));
    let gold = scene.add_standard_material(StandardMaterial {
        color: Vec3::new(1.0, 0.75, 0.2),
        roughness: 0.4,
        toon: 1,
        gradientMap: ramp.slot(),
        rimColor: Vec3::new(1.0, 0.95, 0.9),
        rimIntensity: 0.6,
        rimPower: 3.5,
        emissive: Vec3::new(1.0, 0.7, 0.2),
        emissiveIntensity: 0.4,
        outlineColor: outline,
        outlineWidth: 3.0,
        ..Default::default()
    });
    scene.add_instance(
        ring,
        gold,
        Mat4::from_translation(Vec3::new(-2.6, 1.3, 2.4))
            * Mat4::from_rotation_y(0.5)
            * Mat4::from_rotation_x(std::f32::consts::FRAC_PI_2),
    );
    // The trickster, half dissolved.
    let model = crate::scenes::load("trickster.glb")?;
    let parts = model.add_to(&mut scene);
    for &(_, mat) in &parts.parts {
        let mut m = *scene.standard_material(mat).expect("a material");
        m.toon = 1;
        m.gradientMap = ramp.slot();
        m.dissolve = 0.45;
        m.dissolveScale = 6.0;
        m.dissolveEdgeColor = Vec3::new(1.0, 3.0, 6.0);
        m.dissolveEdgeWidth = 0.08;
        m.rimIntensity = 0.4;
        m.outlineWidth = 2.0;
        m.outlineColor = outline;
        scene.set_standard_material(mat, m);
    }
    let scale = 1.8 / (model.max - model.min).max_element().max(1e-3);
    parts.instance(
        &mut scene,
        Mat4::from_translation(Vec3::new(-0.6, -model.min.y * scale, 1.2))
            * Mat4::from_rotation_y(crate::scenes::TRICKSTER_TO_Z + 0.35)
            * Mat4::from_scale(Vec3::splat(scale)),
    );
    crate::sky_scenes::physical_light_under(&mut scene, Vec3::new(0.55, 0.7, 0.45));
    scene.look.post.outline = Some(og_render::Outline {
        width: 1.5,
        ..Default::default()
    });
    scene.frame.camera = Camera {
        position: Vec3::new(1.2, 1.6, 6.5),
        target: Vec3::new(-0.6, 1.3, -4.0),
        far: 2500.0,
        ..Default::default()
    };
    Ok(scene)
}

/// A curio seller's table in the shrine court, close up. On a linen cloth
/// (sheen) stand clear, frosted and amber glass orbs, a cut gem of high
/// `ior` and a lantern of striped glass (`transmissionMap`), a black pearl
/// and a polished orb under a thin film (iridescence) on a pink velvet
/// cushion, a brushed silver urn (anisotropy) and a lacquered box
/// (clearcoat); behind it the court's torii. The table's planks and the
/// court are plain lit materials.
pub(super) fn curio_stall() -> RenderScene {
    use crate::physical_scenes::{ramp, stripes};
    let mut scene = RenderScene::new();
    crate::shadow_scenes::court(&mut scene);
    crate::stage::kit::prop(&mut scene, "torii").place(
        &mut scene,
        Vec3::new(-0.6, 0.0, -6.5),
        0.0,
        4.2,
    );
    let planks = crate::stage::kit::surface(&mut scene, "planks");
    let table = scene.add_mesh(crate::stage::kit::block(
        Vec3::new(-1.5, 0.0, -0.55),
        Vec3::new(1.5, 0.88, 0.55),
        1.0,
    ));
    scene.add_instance(table, planks, Mat4::IDENTITY);
    let put = |scene: &mut RenderScene, mesh, m: StandardMaterial, t: Mat4| {
        let h = scene.add_standard_material(m);
        scene.add_instance(mesh, h, t);
    };
    // The cloth over the table and down its front.
    let cloth = StandardMaterial {
        color: Vec3::new(0.72, 0.64, 0.5),
        roughness: 0.9,
        sheen: 0.6,
        sheenColor: Vec3::new(1.0, 0.92, 0.8),
        sheenRoughness: 0.5,
        ..Default::default()
    };
    let top = scene.add_mesh(crate::stage::kit::block(
        Vec3::new(-1.56, 0.88, -0.6),
        Vec3::new(1.56, 0.9, 0.6),
        1.0,
    ));
    put(&mut scene, top, cloth, Mat4::IDENTITY);
    let drape = scene.add_mesh(crate::stage::kit::block(
        Vec3::new(-1.56, 0.3, 0.6),
        Vec3::new(1.56, 0.9, 0.62),
        1.0,
    ));
    put(&mut scene, drape, cloth, Mat4::IDENTITY);
    let sphere = scene.add_mesh(shapes::sphere(64, 48));
    let on = |x: f32, z: f32, r: f32| {
        Mat4::from_translation(Vec3::new(x, 0.9 + r, z)) * Mat4::from_scale(Vec3::splat(r * 2.0))
    };
    let glass = StandardMaterial {
        color: Vec3::ONE,
        roughness: 0.02,
        transmission: 1.0,
        thickness: 0.3,
        ior: 1.5,
        ..Default::default()
    };
    put(&mut scene, sphere, glass, on(-1.1, 0.05, 0.17));
    put(
        &mut scene,
        sphere,
        StandardMaterial {
            roughness: 0.35,
            ..glass
        },
        on(-0.62, -0.2, 0.13),
    );
    put(
        &mut scene,
        sphere,
        StandardMaterial {
            attenuationColor: Vec3::new(1.0, 0.55, 0.1),
            attenuationDistance: 0.15,
            ..glass
        },
        on(-0.5, 0.25, 0.12),
    );
    // The gem: a faceted (low-poly) sphere of high ior.
    let facets = scene.add_mesh(shapes::sphere(8, 5));
    put(
        &mut scene,
        facets,
        StandardMaterial {
            ior: 2.4,
            attenuationColor: Vec3::new(0.5, 0.75, 1.0),
            attenuationDistance: 0.3,
            ..glass
        },
        on(-0.1, 0.3, 0.07),
    );
    // The lantern of striped glass.
    let striped = scene.add_texture(stripes(256, 6.0, false));
    let cube = scene.add_mesh(shapes::cuboid(Vec3::ONE));
    put(
        &mut scene,
        cube,
        StandardMaterial {
            transmissionMap: striped.slot(),
            ..glass
        },
        Mat4::from_translation(Vec3::new(-0.05, 1.06, -0.25))
            * Mat4::from_rotation_y(0.5)
            * Mat4::from_scale(Vec3::new(0.24, 0.32, 0.24)),
    );
    // The cushion, the pearl and the filmed orb.
    let film = scene.add_texture(ramp(64));
    put(
        &mut scene,
        cube,
        StandardMaterial {
            color: Vec3::new(0.03, 0.04, 0.18),
            roughness: 0.9,
            sheen: 1.0,
            sheenColor: Vec3::new(1.0, 0.45, 0.7),
            sheenRoughness: 0.35,
            ..Default::default()
        },
        Mat4::from_translation(Vec3::new(0.55, 0.94, 0.0))
            * Mat4::from_rotation_y(-0.2)
            * Mat4::from_scale(Vec3::new(0.62, 0.08, 0.42)),
    );
    put(
        &mut scene,
        sphere,
        StandardMaterial {
            color: Vec3::splat(0.02),
            roughness: 0.15,
            iridescence: 1.0,
            iridescenceIOR: 1.3,
            iridescenceThicknessRange: glam::Vec2::new(200.0, 1200.0),
            iridescenceThicknessMap: film.slot(),
            ..Default::default()
        },
        Mat4::from_translation(Vec3::new(0.38, 1.1, 0.02)) * Mat4::from_scale(Vec3::splat(0.2)),
    );
    put(
        &mut scene,
        sphere,
        StandardMaterial {
            color: Vec3::new(0.8, 0.8, 0.85),
            metalness: 1.0,
            roughness: 0.25,
            iridescence: 1.0,
            iridescenceIOR: 1.8,
            iridescenceThicknessRange: glam::Vec2::new(250.0, 450.0),
            ..Default::default()
        },
        Mat4::from_translation(Vec3::new(0.7, 1.12, -0.05)) * Mat4::from_scale(Vec3::splat(0.24)),
    );
    // The urn: a tall brushed-silver orb on the cloth.
    put(
        &mut scene,
        sphere,
        StandardMaterial {
            color: Vec3::new(0.9, 0.9, 0.92),
            metalness: 1.0,
            roughness: 0.35,
            anisotropy: 0.9,
            ..Default::default()
        },
        Mat4::from_translation(Vec3::new(1.15, 1.18, -0.15))
            * Mat4::from_scale(Vec3::new(0.36, 0.56, 0.36)),
    );
    // A lacquered box, vermilion under a clear coat.
    put(
        &mut scene,
        cube,
        StandardMaterial {
            color: Vec3::new(0.55, 0.05, 0.03),
            roughness: 0.45,
            clearcoat: 1.0,
            clearcoatRoughness: 0.05,
            ..Default::default()
        },
        Mat4::from_translation(Vec3::new(-0.92, 0.99, 0.4))
            * Mat4::from_rotation_y(0.25)
            * Mat4::from_scale(Vec3::new(0.32, 0.18, 0.22)),
    );
    // Afternoon: the sun 30° up from the left and in front, over the
    // wares and onto the court and the hills behind them, so the flags
    // and the hills read in light and not as grazing sky reflection.
    crate::sky_scenes::physical_light_under(&mut scene, Vec3::new(-0.62, 0.55, 0.56));
    scene.frame.camera = Camera {
        position: Vec3::new(0.2, 1.75, 2.5),
        target: Vec3::new(0.0, 1.45, -1.0),
        far: 2500.0,
        ..Default::default()
    };
    scene
}

/// A tileable 256² paper grain (grey, linear): three octaves of periodic
/// value noise from a fixed hash, so a canvas has something to show
/// without an asset.
pub(super) fn paper_grain() -> og_render::TextureData {
    // Value noise with `cells` cells across, wrapping at the tile's edge.
    let noise = |u: f32, v: f32, cells: i32| {
        let (x, y) = (u * cells as f32, v * cells as f32);
        let (x0, y0) = (x.floor() as i32, y.floor() as i32);
        let (fx, fy) = (x - x0 as f32, y - y0 as f32);
        let s = |t: f32| t * t * (3.0 - 2.0 * t);
        let at = |i: i32, j: i32| cell_hash(i.rem_euclid(cells), j.rem_euclid(cells), 0);
        let a = at(x0, y0) + (at(x0 + 1, y0) - at(x0, y0)) * s(fx);
        let b = at(x0, y0 + 1) + (at(x0 + 1, y0 + 1) - at(x0, y0 + 1)) * s(fx);
        a + (b - a) * s(fy)
    };
    crate::scenes::texture(256, ColorSpace::Linear, |u, v| {
        let g = 0.5 * noise(u, v, 64) + 0.3 * noise(u, v, 16) + 0.2 * noise(u, v, 128);
        let b = ((0.35 + 0.65 * g) * 255.0).round() as u8;
        [b, b, b, 255]
    })
}

/// A small hash of a cell (0..1): the paper's grain, the voxels' ragged
/// shapes and shades.
pub(super) fn cell_hash(x: i32, y: i32, z: i32) -> f32 {
    let mut h = (x as u32).wrapping_mul(0x8da6_b343)
        ^ (y as u32).wrapping_mul(0xd816_3841)
        ^ (z as u32).wrapping_mul(0xcb1a_b31f);
    h ^= h >> 13;
    h = h.wrapping_mul(0x5bd1_e995);
    h ^= h >> 15;
    (h & 0xffff) as f32 / 65535.0
}
