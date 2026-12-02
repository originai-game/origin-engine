//! The old town's stage: its high street ([`high_street`]) and market
//! square ([`market_square`]) with their street lamps ([`Lantern`], lit
//! by [`light_lanterns`]), a stall's wares ([`wares`]), a car with its
//! headlights lit ([`car_with_headlights`]), and the moonlit night over
//! any of them ([`night`]).

use crate::sky_scenes::physical_light_under;
use crate::stage::kit;
use glam::{Mat4, Quat, Vec2, Vec3};
use og_render::{LightDesc, LightKind, RenderScene, shapes};

/// A street lamp's lantern: where its glass glows and its light hangs.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Lantern {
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
pub(crate) fn high_street(scene: &mut RenderScene, len: f32) -> Vec<Lantern> {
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
    let grass = kit::surface_tinted(scene, "grass", [0.86, 1.0, 0.72]);
    for (min, max) in [
        (Vec2::new(-260.0, -260.0), Vec2::new(-40.0, 260.0)),
        (Vec2::new(40.0, -260.0), Vec2::new(260.0, 260.0)),
        (Vec2::new(-40.0, -260.0), Vec2::new(40.0, -len - 90.0)),
        (Vec2::new(-40.0, 14.0), Vec2::new(40.0, 260.0)),
    ] {
        let mesh = scene.add_mesh(kit::slab(min, max, 0.0, 7.0));
        scene.add_instance(mesh, grass, Mat4::IDENTITY);
    }
    kit::hills(scene, None);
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
pub(crate) fn light_lanterns(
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
            mobility: og_render::LightMobility::Movable,
        });
    }
}

/// The market's wares at a spot of the street: crates stacked, barrels,
/// and a counter of produce, `turn` about +y.
pub(crate) fn wares(scene: &mut RenderScene, at: Vec3, turn: f32) {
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
pub(crate) fn market_square(scene: &mut RenderScene) {
    let setts = kit::surface_tinted(scene, "cobbles", [0.86, 0.84, 0.8]);
    let (lo, hi) = (Vec2::new(-35.0, -32.0), Vec2::new(35.0, 22.0));
    let square = scene.add_mesh(kit::slab(lo, hi, 0.0, 2.0));
    scene.add_instance(square, setts, Mat4::IDENTITY);
    let grass = kit::surface_tinted(scene, "grass", [0.86, 1.0, 0.72]);
    for (min, max) in [
        (Vec2::new(-260.0, -260.0), Vec2::new(lo.x, 260.0)),
        (Vec2::new(hi.x, -260.0), Vec2::new(260.0, 260.0)),
        (Vec2::new(lo.x, -260.0), Vec2::new(hi.x, lo.y)),
        (Vec2::new(lo.x, hi.y), Vec2::new(hi.x, 260.0)),
    ] {
        let mesh = scene.add_mesh(kit::slab(min, max, 0.0, 7.0));
        scene.add_instance(mesh, grass, Mat4::IDENTITY);
    }
    kit::hills(scene, None);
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
        let h = |n: i32| crate::fx_scenes::hash2(k, n, 0x5a1);
        let at = Vec3::new(-48.0 - h(0) * 70.0, 0.0, 30.0 - h(1) * 110.0);
        pine.place(scene, at, h(2) * 6.0, 12.0 + h(3) * 8.0);
    }
    kit::prop(scene, "watchtower").place(scene, Vec3::new(-70.0, 0.0, -60.0), 0.7, 26.0);
}

/// Night over `scene`: a moonlit sky well after sunset, faint enough that
/// the local lights carry the shot.
pub(crate) fn night(scene: &mut RenderScene) {
    physical_light_under(scene, Vec3::new(-0.4, -0.25, -0.88));
}

/// The kit's car parked with its nose at `nose` (on the ground), facing
/// `heading` (xz), its headlights lit: two spots of `intensity` thrown
/// ahead and down, and glowing lamps where they are. Returns the
/// headlights' positions.
pub(crate) fn car_with_headlights(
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
            mobility: og_render::LightMobility::Movable,
        });
    }
    lights
}
