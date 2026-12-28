//! The old town: its high street ([`high_street`]) and market square
//! ([`market_square`]) with their street lamps ([`Lantern`], lit by
//! [`light_lanterns`]), a stall's wares ([`wares`]), a market stall under
//! a plank roof hung with striped canvas ([`canopy`], its canvas in folds
//! by [`drape_grid`]), and a car with its headlights lit
//! ([`car_with_headlights`]).

use crate::stage::ground::meadow;
use crate::stage::kit;
use crate::stage::textures::{hash2, texture, tiling_fbm};
use glam::{Mat4, Quat, Vec2, Vec3};
use og_render::{
    ColorSpace, LightDesc, LightKind, MeshData, RenderScene, StandardMaterial, Vertex, shapes,
};

/// A street lamp's lantern: where its glass glows and its light hangs.
#[derive(Clone, Copy, Debug)]
pub struct Lantern {
    pub glass: Vec3,
    /// The kerb's side (-1 left, +1 right).
    pub side: f32,
}

/// The old town's high street: setts 8 m wide between kerbed pavements,
/// townhouses shoulder to shoulder on both sides from z = 8 to `len`
/// metres down the street, an iron street lamp every 14 m on each kerb, the
/// watchtower closing the view past its end and hills all round. Returns
/// the lamps' lanterns, nearest first (unlit: a scene lights those it
/// wants).
pub fn high_street(scene: &mut RenderScene, len: f32) -> Vec<Lantern> {
    let setts = kit::surface_tinted(scene, "cobbles", [0.86, 0.84, 0.8]);
    let road = scene.add_mesh(kit::slab(
        Vec2::new(-4.0, -len - 40.0),
        Vec2::new(4.0, 14.0),
        0.0,
        2.0,
    ));
    scene.add_instance(road, setts, Mat4::IDENTITY);
    // The square past the street's end, of the same setts, and grass beyond.
    let square = scene.add_mesh(kit::slab(
        Vec2::new(-40.0, -len - 90.0),
        Vec2::new(40.0, -len - 40.0),
        0.0,
        2.0,
    ));
    scene.add_instance(square, setts, Mat4::IDENTITY);
    let flags = kit::surface_tinted(scene, "cobbles", [0.98, 0.95, 0.9]);
    meadow(
        scene,
        Some([Vec2::new(-40.0, -len - 90.0), Vec2::new(40.0, 14.0)]),
        0.0,
        None,
    );
    let house = kit::prop(scene, "townhouse");
    let lamp = kit::prop(scene, "streetlamp");
    let mut lanterns = Vec::new();
    let houses = (len / 7.8).ceil() as i32 + 1;
    for side in [-1.0f32, 1.0] {
        // The pavement and its kerb, 15 cm up, of larger setts, running on
        // under the houses (their fronts stand on it).
        let pavement = scene.add_mesh(kit::block(
            Vec3::new(if side < 0.0 { -14.0 } else { 4.0 }, 0.0, -len - 40.0),
            Vec3::new(if side < 0.0 { -4.0 } else { 14.0 }, 0.15, 14.0),
            3.2,
        ));
        scene.add_instance(pavement, flags, Mat4::IDENTITY);
        // The houses' fronts on the pavement's back edge, facing the
        // street, each a little taller or lower than its neighbour; the
        // row stops short of the square.
        for k in 0..houses {
            let z = 6.0 - 7.8 * k as f32 + if side > 0.0 { 3.4 } else { 0.0 };
            if z < -len - 36.0 {
                break;
            }
            let height = 11.5 + 2.5 * ((k as f32 * 2.3 + side).sin() * 0.5 + 0.5);
            house.place(
                scene,
                Vec3::new(side * 8.75, 0.15, z),
                -side * std::f32::consts::FRAC_PI_2,
                height,
            );
        }
        for k in 0..((len / 14.0) as i32 + 1) {
            let z = -2.0 - 14.0 * k as f32 + if side > 0.0 { 7.0 } else { 0.0 };
            let foot = Vec3::new(side * 4.4, 0.15, z);
            lamp.place(scene, foot, 0.0, 4.2);
            lanterns.push(Lantern {
                glass: foot + Vec3::Y * 3.35,
                side,
            });
        }
    }
    lanterns.sort_by(|a, b| b.glass.z.total_cmp(&a.glass.z));
    // The watchtower over the square at the street's end.
    kit::prop(scene, "watchtower").place(scene, Vec3::new(9.0, 0.0, -len - 62.0), 2.6, 26.0);
    lanterns
}

/// Lights `lanterns`: a warm glowing bulb in each, and a point light of
/// `intensity` beside it (shadowed for the first `shadowed`), the glass
/// glowing at `glass`.
pub fn light_lanterns(
    scene: &mut RenderScene,
    lanterns: &[Lantern],
    intensity: f32,
    shadowed: usize,
    glass: f32,
) {
    let bulb = scene.add_mesh(shapes::sphere(12, 8));
    let glow = scene.add_standard_material(og_render::StandardMaterial {
        color: Vec3::ZERO,
        emissive: Vec3::new(1.0, 0.72, 0.45),
        emissiveIntensity: glass,
        // Glass that glows: the weather never wets or covers it.
        weathering: 0.0,
        ..Default::default()
    });
    for (i, l) in lanterns.iter().enumerate() {
        scene.add_instance(
            bulb,
            glow,
            Mat4::from_scale_rotation_translation(Vec3::splat(0.16), Quat::IDENTITY, l.glass),
        );
        scene.lighting.lights.push(LightDesc {
            kind: LightKind::Point,
            position: l.glass - Vec3::new(l.side * 0.3, 0.25, 0.0),
            color: Vec3::new(1.0, 0.72, 0.45),
            intensity,
            range: 16.0,
            radius: 0.0,
            cast_shadows: i < shadowed,
            sheltered: false,
            exposure_weight: 1.0,
            mobility: og_render::LightMobility::Movable,
        });
    }
}

/// The market's wares at a spot of the street: crates stacked, barrels,
/// and a counter of produce, `turn` about +y.
pub fn wares(scene: &mut RenderScene, at: Vec3, turn: f32) {
    let r = Mat4::from_translation(at) * Mat4::from_rotation_y(turn);
    let crate_ = kit::prop(scene, "crate");
    let barrel = kit::prop(scene, "winebarrel");
    let counter = kit::prop(scene, "counter");
    let put = |scene: &mut RenderScene, p: &kit::Prop, x: f32, y: f32, z: f32, yaw: f32, h: f32| {
        p.place_by(scene, r * p.transform(Vec3::new(x, y, z), yaw, h));
    };
    put(scene, &counter, 0.0, 0.0, 0.0, 0.0, 1.35);
    put(scene, &crate_, -1.9, 0.0, 0.3, 0.3, 0.6);
    put(scene, &crate_, -1.85, 0.6, 0.25, 0.05, 0.6);
    put(scene, &crate_, -2.6, 0.0, 0.9, -0.4, 0.6);
    put(scene, &barrel, 1.9, 0.0, 0.4, 0.0, 1.0);
    put(scene, &barrel, 2.5, 0.0, 1.1, 1.3, 1.0);
}

/// The old town's market square: setts 70 m across, a row of townhouses
/// along its back (z = -27) and its right side (x = 30) facing in, the
/// left side open to a pine stand and the watchtower on the hills.
pub fn market_square(scene: &mut RenderScene) {
    let setts = kit::surface_tinted(scene, "cobbles", [0.86, 0.84, 0.8]);
    let (lo, hi) = (Vec2::new(-35.0, -32.0), Vec2::new(35.0, 22.0));
    let square = scene.add_mesh(kit::slab(lo, hi, 0.0, 2.0));
    scene.add_instance(square, setts, Mat4::IDENTITY);
    meadow(scene, Some([lo, hi]), 0.0, None);
    let house = kit::prop(scene, "townhouse");
    for k in 0..9 {
        let height = 11.5 + 2.5 * ((k as f32 * 2.3).sin() * 0.5 + 0.5);
        house.place(
            scene,
            Vec3::new(-31.0 + 7.8 * k as f32, 0.0, -28.5),
            0.0,
            height,
        );
    }
    for k in 0..6 {
        let height = 11.0 + 3.0 * ((k as f32 * 1.7 + 1.0).sin() * 0.5 + 0.5);
        house.place(
            scene,
            Vec3::new(31.5, 0.0, -18.0 + 7.8 * k as f32),
            -std::f32::consts::FRAC_PI_2,
            height,
        );
    }
    let pine = kit::prop(scene, "pine");
    for k in 0..40 {
        let h = |n: i32| hash2(k, n, 0x5a1);
        let at = Vec3::new(-48.0 - h(0) * 70.0, 0.0, 30.0 - h(1) * 110.0);
        pine.place(scene, at, h(2) * 6.0, 12.0 + h(3) * 8.0);
    }
    kit::prop(scene, "watchtower").place(scene, Vec3::new(-70.0, 0.0, -60.0), 0.7, 26.0);
}

/// The kit's car parked with its nose at `nose` (on the ground), facing
/// `heading` (xz), its headlights lit: two spots of `intensity` thrown
/// ahead and down, and glowing lamps where they are. Returns the
/// headlights' positions.
pub fn car_with_headlights(
    scene: &mut RenderScene,
    nose: Vec3,
    heading: Vec2,
    intensity: f32,
) -> [Vec3; 2] {
    let car = kit::prop(scene, "car");
    let ahead = Vec3::new(heading.x, 0.0, heading.y).normalize();
    let side = Vec3::new(-ahead.z, 0.0, ahead.x);
    let (length, height) = (3.1, 1.45);
    // The model's nose is its +x: turned so +x points along `heading`.
    let yaw = (-ahead.z).atan2(ahead.x);
    car.place(scene, nose - ahead * (length * 0.5), yaw, height);
    let lamp = scene.add_mesh(shapes::sphere(12, 8));
    let glow = scene.add_standard_material(og_render::StandardMaterial {
        color: Vec3::ZERO,
        emissive: Vec3::new(1.0, 0.95, 0.85),
        emissiveIntensity: 6.0,
        ..Default::default()
    });
    let lights = [-1.0f32, 1.0].map(|s| nose - ahead * 0.12 + side * (s * 0.55) + Vec3::Y * 0.66);
    for p in lights {
        scene.add_instance(
            lamp,
            glow,
            Mat4::from_scale_rotation_translation(Vec3::new(0.16, 0.1, 0.16), Quat::IDENTITY, p),
        );
        scene.lighting.lights.push(LightDesc {
            kind: LightKind::Spot {
                direction: (ahead - Vec3::Y * 0.12).normalize(),
                angle_degrees: 30.0,
                penumbra: 0.35,
            },
            position: p + ahead * 0.1,
            color: Vec3::new(1.0, 0.95, 0.85),
            intensity,
            range: 30.0,
            radius: 0.0,
            cast_shadows: false,
            sheltered: false,
            exposure_weight: 1.0,
            mobility: og_render::LightMobility::Movable,
        });
    }
    lights
}

/// A market stall: its flat plank roof 8 m wide (x -4 to 4) and 6 m deep
/// (z -9 to -3), its underside 3 m up, on four posts, striped canvas
/// hung from its edges, a counter of produce along its back, crates and
/// barrels by it: in front of a camera low on the road at (1.5, 1.6, 4)
/// looking down it, which sees the ground under it.
/// `clustered`: its slab and posts are clustered meshes, drawn through
/// the meshlet path (one level, a cluster per 64 triangles).
pub fn canopy(scene: &mut RenderScene, clustered: bool) {
    let mesh = |scene: &mut RenderScene, data: og_render::MeshData| {
        let clusters = clustered.then(|| one_level(&data));
        let m = scene.add_mesh(data);
        if clusters.is_some() {
            scene.set_mesh_clusters(m, clusters);
        }
        m
    };
    // A plank roof and posts (the kit's planks).
    let wood = kit::surface(scene, "planks");
    let slab = mesh(
        scene,
        kit::block(Vec3::new(-4.0, 3.0, -9.0), Vec3::new(4.0, 3.2, -3.0), 1.5),
    );
    scene.add_instance(slab, wood, Mat4::IDENTITY);
    for x in [-3.8f32, 3.8] {
        for z in [-8.8f32, -3.2] {
            let post = mesh(
                scene,
                kit::block(
                    Vec3::new(x - 0.1, 0.0, z - 0.1),
                    Vec3::new(x + 0.1, 3.0, z + 0.1),
                    1.5,
                ),
            );
            scene.add_instance(post, wood, Mat4::IDENTITY);
        }
    }
    // Striped canvas hung under the roof's front and sides.
    let (front, canvas) = valance(scene, 8.0, 0.55);
    scene.add_instance(
        front,
        canvas,
        Mat4::from_translation(Vec3::new(0.0, 2.45, -2.98)),
    );
    let (side, canvas) = valance(scene, 6.0, 0.55);
    for x in [-3.98f32, 3.98] {
        scene.add_instance(
            side,
            canvas,
            Mat4::from_rotation_translation(
                Quat::from_rotation_y(std::f32::consts::FRAC_PI_2),
                Vec3::new(x, 2.45, -6.0),
            ),
        );
    }
    // The stall's counter of produce along its back, clear of the dry
    // ground before it; crates stacked by its posts and barrels beside.
    let counter = kit::prop(scene, "counter");
    counter.place(scene, Vec3::new(-1.9, 0.0, -8.3), 0.0, 1.35);
    counter.place(scene, Vec3::new(1.9, 0.0, -8.3), 0.08, 1.35);
    let crate_ = kit::prop(scene, "crate");
    let barrel = kit::prop(scene, "barrel");
    for (x, z, y, yaw) in [
        (-4.9f32, -4.0f32, 0.0f32, 0.2f32),
        (-4.95, -4.05, 0.55, 0.5),
        (-5.0, -5.3, 0.0, -0.3),
        (5.0, -8.0, 0.0, 0.4),
    ] {
        crate_.place(scene, Vec3::new(x, y, z), yaw, 0.55);
    }
    barrel.place(scene, Vec3::new(4.9, 0.0, -3.4), 0.0, 1.0);
    barrel.place(scene, Vec3::new(5.4, 0.0, -4.4), 1.2, 1.0);
}

/// `data` as one level of clusters, each of up to 64 of its triangles in
/// order (their bounds from their vertices; a cone that never culls).
fn one_level(data: &og_render::MeshData) -> og_render::meshlet::MeshClusters {
    use og_render::meshlet::{CLUSTER_TRIANGLES, Cluster, ClusterLevel, MeshClusters};
    let pos = |i: &u32| Vec3::from(data.vertices[*i as usize].position);
    let clusters: Vec<Cluster> = data
        .indices
        .chunks(CLUSTER_TRIANGLES * 3)
        .enumerate()
        .map(|(k, ix)| {
            let (lo, hi) = ix
                .iter()
                .map(pos)
                .fold((Vec3::MAX, Vec3::MIN), |(a, b), p| (a.min(p), b.max(p)));
            let center = (lo + hi) * 0.5;
            Cluster {
                first: (k * CLUSTER_TRIANGLES * 3) as u32,
                triangles: (ix.len() / 3) as u32,
                center,
                radius: ix
                    .iter()
                    .map(|i| pos(i).distance(center))
                    .fold(0.0, f32::max),
                cone_axis: Vec3::Y,
                cone_cutoff: 1.0,
                error_center: center,
                error_radius: 1.0,
                ..Default::default()
            }
        })
        .collect();
    let mut indices = data.indices.clone();
    og_render::meshlet::share_corners([(&clusters[..], &mut indices[..])]);
    MeshClusters {
        levels: vec![ClusterLevel {
            first: 0,
            count: indices.len() as u32,
            error: 0.0,
            drawn: data.indices.len() as u32,
            clusters: 0..clusters.len() as u32,
        }],
        dag: false,
        clusters,
        indices,
    }
}

/// A sheet `w` by `h` metres hung in folds from its top edge at its
/// origin (a curtain), over `nx` by `ny` cells, uvs across it.
pub fn drape_grid(w: f32, h: f32, nx: u32, ny: u32) -> MeshData {
    let at = |u: f32, v: f32| {
        // Broad, rounded folds a hand and a half apart, deepening towards
        // the hem, with a slower swell across them (a hung curtain).
        let depth = 0.05 + 0.06 * v;
        let x = (u - 0.5) * w;
        let z = depth * (u * 5.0 * std::f32::consts::TAU).sin()
            + 0.3 * depth * (u * 9.0 * std::f32::consts::TAU + v * 2.0).sin()
            + 0.06 * (u * 1.5 * std::f32::consts::TAU + 0.8).sin();
        Vec3::new(x * (1.0 - 0.06 * v), h * (1.0 - v), z)
    };
    let mut vertices = Vec::new();
    for j in 0..=ny {
        for i in 0..=nx {
            let (u, v) = (i as f32 / nx as f32, j as f32 / ny as f32);
            let e = 1e-3;
            let du = at(u + e, v) - at(u - e, v);
            let dv = at(u, v + e) - at(u, v - e);
            let n = dv.cross(du).normalize();
            vertices.push(Vertex {
                position: at(u, v).to_array(),
                normal: n.to_array(),
                uv: [u, v],
                color: [1.0; 4],
                tangent: [0.0; 4],
            });
        }
    }
    let mut indices = Vec::new();
    for j in 0..ny {
        for i in 0..nx {
            let a = j * (nx + 1) + i;
            let b = a + nx + 1;
            indices.extend([a, b, a + 1, a + 1, b, b + 1]);
        }
    }
    MeshData { vertices, indices }
}

/// A market stall's valance: a strip of red and cream striped canvas
/// `w` metres long, `h` deep, hung in folds from its top edge at its
/// origin (stripes across it, 25 cm each).
fn valance(
    scene: &mut RenderScene,
    w: f32,
    h: f32,
) -> (og_render::MeshHandle, og_render::MaterialHandle) {
    let stripes = (w / 0.25).round().max(1.0);
    let canvas = texture(256, ColorSpace::Srgb, |u, v| {
        let weave = 0.92 + 0.08 * tiling_fbm(u, v, 32, 53);
        let red = [0.62, 0.1, 0.08];
        let cream = [0.86, 0.8, 0.66];
        let c = if (u * 2.0).fract() < 0.5 { red } else { cream };
        // The hem's band a shade darker.
        let hem = if v > 0.82 { 0.8 } else { 1.0 };
        c.map(|x| x * weave * hem)
    });
    let mut mesh = drape_grid(w, h, (stripes as u32) * 6, 8);
    for v in &mut mesh.vertices {
        v.uv[0] *= stripes / 2.0;
    }
    let mesh = scene.add_mesh(mesh);
    let map = scene.add_texture(canvas).slot();
    let material = scene.add_standard_material(StandardMaterial {
        color: Vec3::ONE,
        map,
        roughness: 0.9,
        sheen: 0.6,
        sheenColor: Vec3::splat(0.12),
        sheenRoughness: 0.8,
        side: 2,
        ..Default::default()
    });
    (mesh, material)
}
