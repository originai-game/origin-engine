//! `geometry-masonry`: a broken round tower and its gate, laid stone by
//! stone (og-shape's `masonry`): the gate's arch, its sides through the
//! wall, the break and the wall's back.

use crate::registry::{GfxScene, Variant};
use crate::stage::{ground, kit, light};
use glam::{DVec2, Mat4, Vec2, Vec3};
use og_api::wire;
use og_core::form::Form;
use og_core::math::double;
use og_render::{
    Camera, ColorSpace, Material, MaterialHandle, MeshData, Mips, Projection, RenderScene,
    StandardMaterial, TextureData,
};
use og_shape::generators::Mesh;
use og_shape::generators::masonry::{Cut, Face, Laid, Masonry, courses, faces, heap, lay};

/// Metres one repeat of the stone covers.
pub(super) const TILE: f32 = 0.6;
const WALL: f64 = 1.05;

pub(super) const VARIANTS: &[Variant] = &[
    Variant::look("near", |g| {
        look(g, [0.75, 1.55, 6.1], [-0.55, 1.75, 3.2], 50.0)
    }),
    Variant::look("side", |g| {
        look(g, [1.15, 1.6, 4.9], [-1.1, 1.45, 2.8], 60.0)
    }),
    Variant::look("back", |g| {
        look(g, [-1.2, 1.7, -1.9], [0.5, 1.7, 3.0], 65.0)
    }),
    Variant::look("arch", |g| {
        build(g, 3.6, 1.5, HALF_ARCH)?;
        look(g, [1.6, 1.9, 8.2], [0.0, 1.7, 3.0], 45.0)
    }),
    Variant::look("small", |g| {
        build(g, 1.55, 0.8, HALF_ARCH)?;
        look(g, [4.4, 6.6, 6.4], [0.0, 1.7, 0.0], 50.0)
    }),
    Variant::look("break", |g| look(g, [5.6, 4.6, 4.6], [1.9, 3.1, 1.2], 45.0)),
];

pub(super) fn look(g: &mut GfxScene, from: [f32; 3], to: [f32; 3], fov: f32) -> Result<(), String> {
    g.scene.frame.camera = Camera {
        position: from.into(),
        target: to.into(),
        projection: Projection::Perspective { fov_y_degrees: fov },
        ..Default::default()
    };
    Ok(())
}

/// How high the wall still stands, by its share of the way round.
const RUIN: &[(f64, f64)] = &[
    (0.0, 2.2),
    (0.04, 1.5),
    (0.09, 1.7),
    (0.14, 3.2),
    (0.24, 3.6),
    (0.3, 4.9),
    (0.42, 5.3),
    (0.47, 4.5),
    (0.6, 5.7),
    (0.7, 5.2),
    (0.75, 4.1),
    (0.83, 3.8),
    (0.88, 2.5),
    (0.96, 2.6),
];

/// The same with the break down through the gate's crown.
const HALF_ARCH: &[(f64, f64)] = &[
    (0.0, 2.2),
    (0.04, 1.5),
    (0.14, 3.2),
    (0.3, 4.9),
    (0.47, 4.5),
    (0.62, 5.2),
    (0.69, 3.9),
    (0.718, 2.9),
    (0.73, 2.2),
    (0.76, 1.6),
    (0.8, 1.1),
    (0.86, 1.4),
    (0.96, 2.4),
];

/// The tower of `radius`, its gate `gate` wide with its middle facing +z,
/// broken off along `broken`, and the earth at its foot.
fn tower(radius: f64, gate: f64, broken: &[(f64, f64)]) -> Result<(Laid, Mesh), String> {
    let m = Masonry {
        course: 0.31,
        length: 0.52,
        vary: 0.7,
        bed: 0.27,
        joint: 0.012,
        recess: 0.026,
        ease: 0.014,
        rough: 0.014,
        relief: 0.01,
        chip: 0.22,
        chip_size: 0.075,
        snap: 0.85,
        bite: 0.9,
        tone: 0.34,
        hue: 0.04,
        turn: 2.0,
        form: Form::LIFE,
    };
    let sides = 32;
    let ring: Vec<DVec2> = (0..sides)
        .map(|i| {
            let (s, c) = double::sin_cos(double::to_radians(360.0 * (f64::from(i) + 0.5) / 32.0));
            DVec2::new(radius * c, radius * s)
        })
        .collect();
    let mut all: Vec<Face> = faces(&ring, 0.7).into_iter().map(|f| f.1).collect();
    let round: f64 = (0..ring.len())
        .map(|i| ring[i].distance(ring[(i + 1) % ring.len()]))
        .sum();
    // Plan y is -z: the gate stands three quarters of the way round.
    let mid = 0.725 * round;
    all[0].cuts = vec![Cut {
        s: [mid - gate / 2.0, mid + gate / 2.0],
        y: [0.0, 1.8 + gate / 2.0],
        rise: gate / 2.0,
        ring: 0.42,
    }];
    all[0].broken = broken
        .iter()
        .map(|(t, y)| DVec2::new(t * round, *y))
        .collect();
    let levels = courses(&all, [0.0, 6.0], &m, 11)?;
    let mut out = Laid::default();
    let laid: Vec<Laid> = (all.iter().enumerate())
        .map(|(i, f)| lay(f, WALL, &levels, &m, 11 ^ i as u64))
        .collect::<Result<_, _>>()?;
    let walls: Vec<_> = all
        .iter()
        .zip(&laid)
        .map(|(f, l)| (f, &l.lost[..]))
        .collect();
    let mut fell = heap(&walls, WALL, 0.5, &|_| 0.0, &m, 11)?;
    let earth = std::mem::take(&mut fell.core);
    for l in laid.iter().chain([&fell]) {
        out.append(l);
    }
    Ok((out, earth))
}

fn stone(
    scene: &mut RenderScene,
    pattern: wire::SurfacePattern,
    color: [f32; 3],
    weathering: f32,
    relief: f32,
) -> Result<MaterialHandle, String> {
    let maps = og_generation::og_procgen_surface(Some(&wire::encode_value(&wire::SurfaceDesc {
        pattern,
        seed: 5,
        side: 1024,
        size: glam::Vec2::splat(TILE),
        grain: 0.,
        lamination: 0.,
        knots: 1.,
        relief,
        color: wire::Color {
            r: color[0],
            g: color[1],
            b: color[2],
        },
        moisture: 0.0,
        weathering,
        bands: 0,
        cut: None,
    })))?;
    let mut add = |rgba: Vec<u8>, space| {
        scene.add_texture(TextureData {
            width: maps.side,
            height: maps.side,
            rgba,
            color_space: space,
            mips: Mips::Generate,
        })
    };
    let color = add(maps.albedo.clone(), ColorSpace::Srgb);
    let normal = add(maps.normal.clone(), ColorSpace::Linear);
    let orm = add(maps.orm.clone(), ColorSpace::Linear);
    Ok(scene.add_material(Material {
        base_color_texture: Some(color),
        normal_texture: Some(normal),
        metallic_roughness_texture: Some(orm),
        metallic: 0.0,
        roughness: 1.0,
        ..Default::default()
    }))
}

/// The materials of worn stone, broken stone, mortar and earth.
pub(super) fn stones(scene: &mut RenderScene) -> Result<[MaterialHandle; 4], String> {
    let worn = stone(
        scene,
        wire::SurfacePattern::Stone,
        [0.4, 0.37, 0.31],
        0.35,
        0.012,
    )?;
    let fresh = stone(
        scene,
        wire::SurfacePattern::Stone,
        [0.43, 0.4, 0.34],
        0.12,
        0.02,
    )?;
    let mortar = stone(
        scene,
        wire::SurfacePattern::Stone,
        [0.24, 0.215, 0.18],
        0.1,
        0.03,
    )?;
    let soil = stone(
        scene,
        wire::SurfacePattern::Soil,
        [0.13, 0.095, 0.055],
        0.3,
        0.03,
    )?;
    Ok([worn, fresh, mortar, soil])
}

fn mesh(m: &Mesh) -> MeshData {
    let mut out = super::shapes::from_geom(m.clone());
    for v in &mut out.vertices {
        v.uv = v.uv.map(|x| x / TILE);
    }
    out
}

pub(super) fn masonry(g: &mut GfxScene) -> Result<(), String> {
    build(g, 3.6, 1.5, RUIN)
}

fn build(g: &mut GfxScene, radius: f64, gate: f64, broken: &[(f64, f64)]) -> Result<(), String> {
    let mut scene = RenderScene::new();
    let (l, earth) = tower(radius, gate, broken)?;
    let [worn, fresh, mortar, soil] = stones(&mut scene)?;
    for (m, material) in [
        (&l.stones, worn),
        (&l.breaks, fresh),
        (&l.core, mortar),
        (&earth, soil),
    ] {
        let h = scene.add_mesh(mesh(m));
        scene.add_instance(h, material, Mat4::IDENTITY);
    }
    meadow(&mut scene, 24.0);
    g.scene = scene;
    look(g, [3.6, 2.2, 10.5], [0.0, 2.3, 0.0], 45.0)
}

/// Turf `half` metres out each way, its hills beyond, in daylight.
pub(super) fn meadow(scene: &mut RenderScene, half: f32) {
    // Scanned turf that does not repeat, running out to the same turf and
    // its hills.
    let near = Vec2::splat(half);
    let turf = kit::surface_tinted(scene, "grass", [0.86, 1.0, 0.72]);
    let turf = StandardMaterial {
        stochastic: 1.0,
        ..*scene.standard_material(turf).expect("just added")
    };
    let turf = scene.add_standard_material(turf);
    let slab = scene.add_mesh(kit::slab(-near, near, 0.0, 2.5));
    scene.add_instance(slab, turf, Mat4::IDENTITY);
    ground::meadow(scene, Some([-near, near]), 0.0, None);
    light::physical_light_under(scene, Vec3::new(0.55, 0.62, 0.6));
    scene.lighting.light.max_shadow_distance = 60.0;
}
