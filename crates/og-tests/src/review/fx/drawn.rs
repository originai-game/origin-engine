//! Trial: surfaces an author's distance function draws in a box (`shape_at`).

use crate::registry::GfxScene;
use crate::stage::clock::tick_update;
use crate::stage::kit;
use glam::{Mat4, Vec3};
use og_render::{Camera, LightDesc, Material, MaterialShader, RenderScene, shapes};

/// Two masses that part and meet again, a thread between them that thins and
/// snaps, and a drop one throws up and takes back.
pub(super) const SLIME: &str = "fn slime(p: vec3<f32>, t: f32) -> f32 {
  let s = 0.5 - 0.5 * cos(t * 0.9);
  let away = 0.38 + 0.54 * s;
  let a = vec3<f32>(-away, -0.26 + 0.03 * sin(t * 2.3), 0.0);
  let b = vec3<f32>(away, -0.3 + 0.03 * sin(t * 2.9 + 1.0), 0.1);
  var l = sd_ellipsoid(p - a, vec3<f32>(0.46, 0.42, 0.44));
  l = join(l, sd_ellipsoid(p - vec3<f32>(a.x, -0.68, 0.0), vec3<f32>(0.54, 0.07, 0.52)), 0.15);
  l = join(l, sd_sphere(p - a - vec3<f32>(-0.1, 0.32 + 0.36 * (0.5 - 0.5 * cos(t * 0.7)), 0.0), 0.12), 0.2);
  var r = sd_ellipsoid(p - b, vec3<f32>(0.4, 0.36, 0.4));
  r = join(r, sd_ellipsoid(p - vec3<f32>(b.x, -0.68, 0.1), vec3<f32>(0.5, 0.07, 0.48)), 0.15);
  let ab = b - a;
  let h = clamp(dot(p - a, ab) / dot(ab, ab), 0.0, 1.0);
  let off = 2.0 * h - 1.0;
  let waist = mix(0.17, -0.03, smoothstep(0.0, 0.8, s)) + 0.1 * off * off;
  let sag = vec3<f32>(0.0, (0.12 * s - 0.1) * (1.0 - off * off), 0.0);
  return join(join(l, r, 0.14), length(p - a - ab * h + sag) - waist, 0.1);
}
fn shape_at(h: Hook, p: Params) -> f32 { return slime(h.local, h.time); }
fn surface_color(h: Hook, p: Params, c: vec4<f32>) -> vec4<f32> { return vec4<f32>(0.1, 0.5, 0.12, 1.0); }
fn surface_roughness(h: Hook, p: Params, r: f32) -> f32 { return 0.12; }
fn surface_emissive(h: Hook, p: Params, e: vec3<f32>) -> vec3<f32> {
  let thin = saturate(1.0 + slime(h.local - h.normal * 0.22, h.time) / 0.22);
  return vec3<f32>(0.12, 0.5, 0.08) * thin * 0.5;
}
";
/// A mound that heaves and creeps, its crust parted by glowing cracks.
const LAVA: &str = "fn crust(p: vec3<f32>, t: f32) -> f32 {
  let q = p + vec3<f32>(0.12 * t, 0.05 * t, 0.0);
  return abs(fbm3(q, 1.7, 2, 11u)) + 0.35 * abs(fbm3(q, 4.3, 1, 5u));
}
fn lava(p: vec3<f32>, t: f32) -> f32 {
  var d = sd_ellipsoid(p - vec3<f32>(0.0, -0.6, 0.0), vec3<f32>(1.35, 0.75, 1.1));
  for (var i = 0; i < 3; i++) {
    let k = f32(i) * 2.4;
    let up = fract(t * 0.11 + f32(i) * 0.37);
    d = join(d, sd_sphere(p - vec3<f32>(0.6 * cos(k), -0.5 + 0.55 * sin(PI * up), 0.5 * sin(k)), 0.3 * sin(PI * up)), 0.3);
  }
  return d;
}
fn shape_at(h: Hook, p: Params) -> f32 {
  let d = lava(h.local, h.time);
  if (d > 0.2) { return d - 0.1; }
  return d - 0.1 * smoothstep(0.0, 0.16, crust(h.local, h.time));
}
fn surface_color(h: Hook, p: Params, c: vec4<f32>) -> vec4<f32> { return vec4<f32>(0.05, 0.04, 0.038, 1.0); }
fn surface_roughness(h: Hook, p: Params, r: f32) -> f32 { return 0.75; }
fn surface_emissive(h: Hook, p: Params, e: vec3<f32>) -> vec3<f32> {
  let heat = 1.0 - smoothstep(0.0, 0.13, crust(h.local, h.time));
  return mix(vec3<f32>(1.6, 0.12, 0.01), vec3<f32>(5.0, 1.7, 0.3), heat) * heat;
}
";
/// The lava with a crust of rock: its grain is asked once a pixel, in the
/// hooks, and the noise of its cracks only where a ray is within reach of it.
const ROCK: &str = "fn crust(p: vec3<f32>, t: f32) -> f32 {
  let q = p + vec3<f32>(0.12 * t, 0.05 * t, 0.0);
  return 1.25 * abs(fbm3(q, 1.8, 2, 11u));
}
fn lava(p: vec3<f32>, t: f32) -> f32 {
  var d = sd_ellipsoid(p - vec3<f32>(0.0, -0.6, 0.0), vec3<f32>(1.35, 0.75, 1.1));
  for (var i = 0; i < 3; i++) {
    let k = f32(i) * 2.4;
    let up = fract(t * 0.11 + f32(i) * 0.37);
    d = join(d, sd_sphere(p - vec3<f32>(0.6 * cos(k), -0.5 + 0.55 * sin(PI * up), 0.5 * sin(k)), 0.3 * sin(PI * up)), 0.3);
  }
  return d;
}
fn shape_at(h: Hook, p: Params) -> f32 {
  let d = lava(h.local, h.time);
  if (d > 0.12) { return d - 0.1; }
  return d - 0.1 * smoothstep(0.0, 0.16, crust(h.local, h.time));
}
// The rock's grain, which drifts with the crust: its height (-1 to 1) and slope.
fn grain(h: Hook) -> vec4<f32> {
  let q = h.local + vec3<f32>(0.12 * h.time, 0.05 * h.time, 0.0);
  let a = grad_noise3_deriv(q * 8.0, 3u);
  let b = grad_noise3_deriv(q * 23.0, 9u);
  let c = grad_noise3_deriv(q * 61.0, 4u);
  let near = smoothstep(16.0, 5.0, length(h.world - h.eye));
  return vec4<f32>(0.6 * a.x + 0.4 * b.x, 0.28 * a.yzw + (0.3 * b.yzw + 0.22 * c.yzw) * near);
}
fn surface_normal(h: Hook, p: Params, n: vec3<f32>) -> vec3<f32> {
  let g = grain(h).yzw;
  return normalize(n - g + n * dot(g, n));
}
fn surface_color(h: Hook, p: Params, c: vec4<f32>) -> vec4<f32> {
  let g = grain(h).x;
  return vec4<f32>(mix(vec3<f32>(0.03, 0.027, 0.028), vec3<f32>(0.1, 0.082, 0.07), saturate(0.5 + 0.9 * g)), 1.0);
}
fn surface_roughness(h: Hook, p: Params, r: f32) -> f32 { return clamp(0.78 - 0.55 * grain(h).x, 0.45, 1.0); }
fn surface_emissive(h: Hook, p: Params, e: vec3<f32>) -> vec3<f32> {
  let heat = 1.0 - smoothstep(0.0, 0.13, crust(h.local, h.time) + 0.03 * grain(h).x);
  return mix(vec3<f32>(1.6, 0.12, 0.01), vec3<f32>(5.0, 1.7, 0.3), heat) * heat;
}
";
const BALL: &str = "fn shape_at(h: Hook, p: Params) -> f32 { return sd_sphere(h.local, 0.5); }";

pub(super) fn env(name: &str, or: f32) -> f32 {
    std::env::var(name)
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(or)
}

pub(super) fn drawn(
    scene: &mut RenderScene,
    code: &str,
    size: Vec3,
    material: Material,
    places: &[Mat4],
) {
    let shader = scene.add_shader(MaterialShader {
        name: "drawn".into(),
        code: code.into(),
        params: Vec::new(),
        mode: Default::default(),
    });
    let material = scene.add_material(material);
    scene.set_material_shader(material, Some(shader));
    let mesh = scene.add_mesh(shapes::cuboid(size));
    for at in places {
        scene.add_instance(mesh, material, *at);
    }
}

fn red() -> Material {
    Material {
        base_color: [0.55, 0.12, 0.08, 1.0],
        roughness: 0.35,
        ..Default::default()
    }
}

pub(super) const SLIME_SIZE: Vec3 = Vec3::new(3.0, 1.5, 1.6);
const LAVA_SIZE: Vec3 = Vec3::new(3.2, 1.5, 2.8);

/// The slime, the lava, and a ball drawn beside a mesh's. OG_SHAPE_EYE: 1 the
/// slime close, 2 the lava close, 3 the balls, 4 inside the slime's box.
pub(super) fn scene(g: &mut GfxScene) -> Result<(), String> {
    let mut scene = RenderScene::new();
    crate::stage::court::court(&mut scene);
    let at = Mat4::from_translation;
    kit::prop(&mut scene, "torii").place(&mut scene, Vec3::new(0.0, 0.0, -3.4), 0.0, 4.2);
    drawn(
        &mut scene,
        SLIME,
        SLIME_SIZE,
        Material::default(),
        &[at(Vec3::new(-1.9, 0.74, 0.6))],
    );
    drawn(
        &mut scene,
        if env("OG_SHAPE_SMOOTH", 0.0) > 0.0 {
            LAVA
        } else {
            ROCK
        },
        LAVA_SIZE,
        Material::default(),
        &[at(Vec3::new(2.0, 0.74, 0.0))],
    );
    let turned = Mat4::from_rotation_y(0.7) * Mat4::from_scale(Vec3::new(1.0, 1.4, 1.0));
    drawn(
        &mut scene,
        BALL,
        Vec3::ONE,
        red(),
        &[
            at(Vec3::new(-6.7, 0.5, 0.6)),
            at(Vec3::new(-8.0, 0.7, 0.6)) * turned,
        ],
    );
    let ball = scene.add_mesh(shapes::sphere(96, 64));
    let paint = scene.add_material(red());
    // (The kit's sphere is a metre wide.)
    scene.add_instance(ball, paint, at(Vec3::new(-5.4, 0.5, 0.6)));
    scene.add_instance(ball, paint, at(Vec3::new(-4.1, 0.7, 0.6)) * turned);
    // The same small ball drawn and a mesh's over a smooth slab: their shadows.
    let slab = scene.add_mesh(shapes::cuboid(Vec3::new(2.4, 0.3, 1.6)));
    let pale = scene.add_material(Material {
        base_color: [0.6, 0.6, 0.6, 1.0],
        roughness: 0.9,
        ..Default::default()
    });
    scene.add_instance(slab, pale, at(Vec3::new(6.4, 0.15, 1.0)));
    let small = Mat4::from_scale(Vec3::splat(0.26));
    scene.add_instance(ball, paint, at(Vec3::new(6.1, 0.8, 1.2)) * small);
    drawn(
        &mut scene,
        BALL,
        Vec3::ONE,
        red(),
        &[at(Vec3::new(7.1, 0.8, 1.2)) * small],
    );
    // Shades part of the slime.
    let stone = scene.add_material(Material {
        base_color: [0.5, 0.48, 0.45, 1.0],
        roughness: 0.8,
        ..Default::default()
    });
    let post = scene.add_mesh(shapes::cuboid(Vec3::new(0.2, 2.6, 0.2)));
    scene.add_instance(post, stone, at(Vec3::new(-0.2, 1.3, 0.9)));
    scene.lighting.lights.push(LightDesc {
        position: Vec3::new(-3.6, 1.6, 1.8),
        color: Vec3::new(1.0, 0.6, 0.3),
        intensity: 12.0,
        range: 7.0,
        cast_shadows: true,
        ..Default::default()
    });
    crate::stage::light::physical_light_under(&mut scene, Vec3::new(0.8, 0.6, 0.5));
    let (position, target) = match env("OG_SHAPE_EYE", 0.0) as u32 {
        1 => (Vec3::new(-2.3, 1.5, 3.4), Vec3::new(-1.9, 0.5, 0.6)),
        2 => (Vec3::new(2.4, 1.9, 3.2), Vec3::new(2.0, 0.5, 0.0)),
        3 => (Vec3::new(-6.0, 1.2, 3.8), Vec3::new(-6.0, 0.5, 0.6)),
        5 => (Vec3::new(6.3, 2.0, 3.2), Vec3::new(6.3, 0.4, 1.0)),
        4 => (Vec3::new(-0.7, 1.1, 0.9), Vec3::new(-2.4, 0.4, 0.5)),
        _ => (Vec3::new(0.0, 2.2, 7.2), Vec3::new(0.0, 0.8, 0.0)),
    };
    scene.frame.camera = Camera {
        position,
        target,
        far: 2500.0,
        ..Default::default()
    };
    g.scene = scene;
    g.frames = 90;
    g.update = Some(if env("OG_SHAPE_WALK", 0.0) > 0.0 {
        walk
    } else {
        tick_update
    });
    Ok(())
}

fn walk(scene: &mut RenderScene, frame: u32) {
    tick_update(scene, frame);
    let t = (frame.saturating_sub(90) as f32 / 60.0).min(8.0) / 8.0;
    let c = &mut scene.frame.camera;
    c.position = Vec3::new(-4.4, 1.7, 3.6).lerp(Vec3::new(4.2, 1.6, 3.2), t);
    c.target = Vec3::new(-1.9, 0.5, 0.6).lerp(Vec3::new(2.0, 0.6, 0.0), t);
}

/// One ball alone on the court, the same place and view: OG_SHAPE_KIND 2
/// drawn, 3 a mesh's. OG_SHAPE_LAMP 0 without the lamp.
pub(super) fn pair(g: &mut GfxScene) -> Result<(), String> {
    let mut scene = RenderScene::new();
    crate::stage::court::court(&mut scene);
    let at = Mat4::from_translation(Vec3::new(0.0, 0.5, 0.0));
    if env("OG_SHAPE_KIND", 2.0) > 2.5 {
        let ball = scene.add_mesh(shapes::sphere(192, 128));
        let paint = scene.add_material(red());
        scene.add_instance(ball, paint, at);
    } else {
        drawn(&mut scene, BALL, Vec3::splat(1.1), red(), &[at]);
    }
    if env("OG_SHAPE_LAMP", 1.0) > 0.0 {
        scene.lighting.lights.push(LightDesc {
            position: Vec3::new(-1.6, 1.4, 1.2),
            color: Vec3::new(1.0, 0.6, 0.3),
            intensity: 6.0,
            range: 7.0,
            cast_shadows: true,
            ..Default::default()
        });
    }
    crate::stage::light::physical_light_under(&mut scene, Vec3::new(0.8, 0.6, 0.5));
    scene.frame.camera = Camera {
        position: Vec3::new(0.0, 0.9, 2.2),
        target: Vec3::new(0.0, 0.45, 0.0),
        far: 2500.0,
        ..Default::default()
    };
    g.scene = scene;
    g.frames = 90;
    g.update = Some(tick_update);
    Ok(())
}

/// OG_SHAPE_N (0 none) of OG_SHAPE_KIND (0 slime, 1 smooth lava, 2 a drawn
/// ball, 3 a mesh's, 4 rocky lava), the front of each one's box OG_SHAPE_FILL percent of the screen.
pub(super) fn cost(g: &mut GfxScene) -> Result<(), String> {
    let mut scene = RenderScene::new();
    crate::stage::court::court(&mut scene);
    crate::stage::light::physical_light_under(&mut scene, Vec3::new(0.8, 0.6, 0.5));
    let n = env("OG_SHAPE_N", 1.0) as u32;
    let fill = env("OG_SHAPE_FILL", 50.0) / 100.0;
    let kind = env("OG_SHAPE_KIND", 0.0) as usize % 5;
    let size = [SLIME_SIZE, LAVA_SIZE, Vec3::ONE, Vec3::ONE, LAVA_SIZE][kind];
    let half = 25f32.to_radians().tan();
    let screen = 4.0 * half * half * 16.0 / 9.0;
    let near = if fill >= 1.0 {
        (size.x / (2.0 * half * 16.0 / 9.0)).min(size.y / (2.0 * half)) * 0.98
    } else {
        (size.x * size.y / (fill * screen)).sqrt()
    };
    let wide = 2.0 * half * near * 16.0 / 9.0;
    let places: Vec<Mat4> = (0..n)
        .map(|i| {
            let (x, y) = match n {
                1 => (0.0, 0.0),
                _ => (
                    ((i % 5) as f32 - 2.0) * wide / 5.0,
                    ((i / 5) as f32 - 0.5) * wide / 5.0,
                ),
            };
            Mat4::from_translation(Vec3::new(x, 6.0 + y, 12.0 - near - size.z * 0.5))
        })
        .collect();
    match kind {
        3 => {
            let ball = scene.add_mesh(shapes::sphere(96, 64));
            let paint = scene.add_material(red());
            for at in &places {
                scene.add_instance(ball, paint, *at);
            }
        }
        _ if n > 0 => drawn(
            &mut scene,
            [SLIME, LAVA, BALL, BALL, ROCK][kind],
            size,
            red(),
            &places,
        ),
        _ => {}
    }
    scene.frame.camera = Camera {
        position: Vec3::new(0.0, 6.0, 12.0),
        target: Vec3::new(0.0, 6.0, 0.0),
        far: 2500.0,
        ..Default::default()
    };
    g.scene = scene;
    g.frames = 90;
    g.update = Some(tick_update);
    Ok(())
}
