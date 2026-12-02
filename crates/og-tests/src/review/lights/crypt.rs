//! A stone crypt lit through its door and windows and by lamps: light
//! cookies, and a shadowed lamp in a glass box that casts no shadow.

use crate::light_scenes::{glow, put, quad};
use crate::registry::GfxScene;
use crate::sky_scenes::physical_light_under;
use crate::stage::kit;
use glam::{Mat4, Quat, Vec3};
use og_render::{
    Camera, ColorSpace, LightCookie, LightDesc, LightKind, Material, Mips, RenderScene,
    StandardMaterial, TextureData, shapes,
};

/// `lights-crypt`: the crypt ([`crypt_room`]) on a sunny morning, seen from
/// beside its door looking west at the altar.
///
/// - The sun, low in the east, reaches the floor only through the door
///   (the roof and the walls shadow the rest): a bright patch on the
///   flags on the right.
/// - Light cookies: a spot just inside a rose window high in the south
///   wall, whose stained-glass cookie (red, blue, amber and green panes in
///   dark leading round a white boss) lays the window's colours across the
///   floor and the altar; and on the floor a pierced brass lantern, a
///   point light with a cube cookie (six faces, each a grid of round
///   holes, closed above) dotting the walls and the floor round it.
/// - A shadowed point light hanging from the roof in a glowing glass box
///   that casts no shadow (`Instance::cast_shadows` false): its light
///   leaves the box and reaches the altar and the column, throwing the
///   barrel's shadow beside them.
pub(super) fn crypt(g: &mut GfxScene) -> Result<(), String> {
    let mut scene = RenderScene::new();
    crypt_room(&mut scene);
    physical_light_under(&mut scene, Vec3::new(0.75, 0.42, 0.3));
    scene.lighting.light.max_shadow_distance = 70.0;
    cookies(&mut scene);
    glass_lamp(&mut scene, Vec3::new(0.4, 2.2, 0.6));
    scene.frame.camera = Camera {
        position: Vec3::new(3.5, 2.4, 2.8),
        target: Vec3::new(-3.0, 0.6, -0.9),
        ..Default::default()
    };
    g.scene = scene;
    Ok(())
}

/// The rose window's spot with its stained-glass cookie, and the brass
/// floor lantern's point light with its cube cookie.
fn cookies(scene: &mut RenderScene) {
    let window = |x: u32, y: u32| {
        let (dx, dy) = (x as f32 - 63.5, y as f32 - 63.5);
        let r = (dx * dx + dy * dy).sqrt();
        let a = dy.atan2(dx) / std::f32::consts::TAU + 0.5;
        if r > 60.0 {
            return [6, 5, 4];
        }
        if r < 12.0 {
            return if r > 10.0 {
                [10, 8, 6]
            } else {
                [250, 245, 225]
            };
        }
        let ring = if r < 36.0 { 0 } else { 1 };
        let sectors = if ring == 0 { 8.0 } else { 16.0 };
        let s = a * sectors;
        let lead = (s - s.round()).abs() * (r * std::f32::consts::TAU / sectors) < 1.2
            || (r - 36.0).abs() < 1.5
            || (r - 58.5).abs() < 1.5;
        if lead {
            return [10, 8, 6];
        }
        let palette = [[230, 40, 35], [40, 80, 235], [255, 185, 60], [60, 170, 80]];
        palette[(s.floor() as usize + ring * 2) % 4]
    };
    let glass = scene.add_texture(texture(128, 128, window));
    let cube = scene.add_texture(texture(32, 32 * 6, |x, y| {
        let (face, fy) = (y / 32, y % 32);
        let (cx, cy) = ((x % 8) as f32 - 3.5, (fy % 8) as f32 - 3.5);
        let hole = cx * cx + cy * cy < 4.5;
        match face {
            2 => [8, 8, 8],
            _ if hole => [255, 200, 120],
            _ => [8, 8, 8],
        }
    }));
    // The window: its glass glows in the wall, the spot just inside it.
    let pane = Vec3::new(0.2, 3.0, 3.98);
    put(
        scene,
        quad(
            pane + Vec3::new(0.6, -0.6, 0.0),
            pane + Vec3::new(-0.6, -0.6, 0.0),
            pane + Vec3::new(-0.6, 0.6, 0.0),
            pane + Vec3::new(0.6, 0.6, 0.0),
        ),
        StandardMaterial {
            color: Vec3::ZERO,
            emissive: Vec3::ONE,
            emissiveIntensity: 1.5,
            emissiveMap: glass.slot(),
            ..Default::default()
        },
        Mat4::IDENTITY,
    );
    let lamp = Vec3::new(0.2, 0.45, 2.6);
    let first = scene.lighting.lights.len();
    scene.lighting.lights.extend([
        LightDesc {
            kind: LightKind::Spot {
                direction: Vec3::new(-0.45, -0.7, -0.75).normalize(),
                angle_degrees: 26.0,
                penumbra: 0.1,
            },
            position: pane - Vec3::Z * 0.1,
            color: Vec3::new(0.9, 0.92, 1.0),
            intensity: 90.0,
            range: 14.0,
            radius: 0.0,
            cast_shadows: false,
            mobility: og_render::LightMobility::Movable,
        },
        LightDesc {
            kind: LightKind::Point,
            position: lamp,
            color: Vec3::new(1.0, 0.75, 0.45),
            intensity: 10.0,
            range: 8.0,
            radius: 0.0,
            cast_shadows: false,
            mobility: og_render::LightMobility::Movable,
        },
    ]);
    scene.lighting.light_cookies.extend([
        LightCookie {
            light: first,
            texture: glass,
        },
        LightCookie {
            light: first + 1,
            texture: cube,
        },
    ]);
    // The lantern's brass body, its flame glowing through it.
    put(
        scene,
        shapes::sphere(16, 8),
        glow(Vec3::new(1.0, 0.7, 0.35), 2.0),
        Mat4::from_scale_rotation_translation(Vec3::splat(0.1), Quat::IDENTITY, lamp),
    );
}

/// A lamp hanging on a chain from the roof at `lamp`: a shadowed point
/// light inside a glowing glass box that casts no shadow (and receives).
fn glass_lamp(scene: &mut RenderScene, lamp: Vec3) {
    let glass = scene.add_material(Material {
        base_color: [1.0, 0.8, 0.4, 1.0],
        emissive: [0.45, 0.26, 0.1],
        ..Default::default()
    });
    let iron = scene.add_material(Material {
        base_color: [0.05, 0.05, 0.05, 1.0],
        metallic: 1.0,
        roughness: 0.5,
        ..Default::default()
    });
    let drop = ROOF - lamp.y - 0.15;
    let chain = scene.add_mesh(shapes::cuboid(Vec3::new(0.03, drop, 0.03)));
    scene.add_instance(
        chain,
        iron,
        Mat4::from_translation(lamp + Vec3::Y * (0.15 + drop * 0.5)),
    );
    let lantern = scene.add_mesh(shapes::cuboid(Vec3::new(0.16, 0.24, 0.16)));
    scene.objects.instances.push(og_render::Instance {
        mesh: lantern,
        material: glass,
        transform: Mat4::from_translation(lamp),
        material_layer: None,
        fx: og_render::InstanceFx::NONE,
        cast_shadows: false,
        receive_shadows: true,
        sway: 0.0,
    });
    scene.lighting.lights.push(LightDesc {
        position: lamp,
        color: Vec3::new(1.0, 0.62, 0.3),
        intensity: 22.0,
        range: 9.0,
        cast_shadows: true,
        ..Default::default()
    });
}

/// The crypt's walls' height (its roof's underside).
const ROOF: f32 = 4.0;

/// A crypt of rubble stone: a vaulted room 8 m square inside, walls 0.6 m
/// thick and 4 m high under a stone roof, a door 2.4 m wide and 3 m high
/// in its east wall; inside, an altar against the west wall, a column on
/// its left, a stone sarcophagus against the north wall, a barrel between
/// the hanging lamp and the column, and crates by the door. Outside, a
/// meadow under hills. Lit by nothing: the scene lights it.
fn crypt_room(scene: &mut RenderScene) {
    let grass = kit::surface_tinted(scene, "grass", [0.86, 1.0, 0.72]);
    let field = scene.add_mesh(kit::slab(
        glam::Vec2::splat(-200.0),
        glam::Vec2::splat(200.0),
        0.0,
        7.0,
    ));
    scene.add_instance(field, grass, Mat4::IDENTITY);
    kit::hills(scene, None);
    let stone = kit::surface_tinted(scene, "stone", [0.92, 0.88, 0.82]);
    let flags = kit::surface_tinted(scene, "cobbles", [0.7, 0.68, 0.64]);
    let (half, t, h) = (4.0f32, 0.6f32, ROOF);
    let wall = |scene: &mut RenderScene, min: Vec3, max: Vec3| {
        let mesh = scene.add_mesh(kit::block(min, max, 2.4));
        scene.add_instance(mesh, stone, Mat4::IDENTITY);
    };
    let o = half + t;
    let floor = scene.add_mesh(kit::slab(
        glam::Vec2::splat(-half),
        glam::Vec2::splat(half),
        0.01,
        1.6,
    ));
    scene.add_instance(floor, flags, Mat4::IDENTITY);
    wall(scene, Vec3::new(-o, 0.0, -o), Vec3::new(o, h, -half));
    wall(scene, Vec3::new(-o, 0.0, half), Vec3::new(o, h, o));
    wall(scene, Vec3::new(-o, 0.0, -half), Vec3::new(-half, h, half));
    let (door, door_h) = (1.2f32, 3.0f32);
    wall(scene, Vec3::new(half, 0.0, -half), Vec3::new(o, h, -door));
    wall(scene, Vec3::new(half, 0.0, door), Vec3::new(o, h, half));
    wall(scene, Vec3::new(half, door_h, -door), Vec3::new(o, h, door));
    wall(scene, Vec3::new(-o, h, -o), Vec3::new(o, h + 0.4, o));
    // The altar, its top slab overhanging; the sarcophagus by the north wall.
    wall(scene, Vec3::new(-3.7, 0.0, -1.1), Vec3::new(-2.3, 1.0, 1.1));
    wall(
        scene,
        Vec3::new(-3.8, 1.0, -1.25),
        Vec3::new(-2.15, 1.15, 1.25),
    );
    wall(scene, Vec3::new(-0.6, 0.0, -3.9), Vec3::new(1.6, 0.8, -2.9));
    wall(
        scene,
        Vec3::new(-0.7, 0.8, -4.0),
        Vec3::new(1.7, 0.95, -2.8),
    );
    kit::prop(scene, "column").place(scene, Vec3::new(-1.6, 0.0, -2.2), 0.4, h);
    kit::prop(scene, "winebarrel").place(scene, Vec3::new(-0.2, 0.0, -1.4), 0.7, 1.05);
    let crate_ = kit::prop(scene, "crate");
    crate_.place(scene, Vec3::new(3.2, 0.0, -3.2), 0.2, 0.6);
    crate_.place(scene, Vec3::new(3.25, 0.6, -3.15), -0.1, 0.6);
    crate_.place(scene, Vec3::new(3.3, 0.0, 3.2), 0.5, 0.6);
}

/// A `width` × `height` sRGB texture of `f(x, y)`, unmipmapped (a
/// cookie's texels are its pattern).
fn texture(width: u32, height: u32, f: impl Fn(u32, u32) -> [u8; 3]) -> TextureData {
    let mut rgba = Vec::with_capacity((width * height * 4) as usize);
    for y in 0..height {
        for x in 0..width {
            let [r, g, b] = f(x, y);
            rgba.extend([r, g, b, 255]);
        }
    }
    TextureData {
        width,
        height,
        rgba,
        color_space: ColorSpace::Srgb,
        mips: Mips::None,
    }
}
