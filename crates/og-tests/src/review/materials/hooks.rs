//! Material shader hooks (`MaterialShader`): every kind of hook and both
//! modes on one patch of ground.

use crate::registry::GfxScene;
use crate::review::characters::kraken::tentacle;
use crate::stage::ground::terrain;
use crate::stage::models::bend_palette;
use glam::{Mat4, Quat, Vec3};
use og_render::{
    Camera, MaterialShader, MeshData, ParamKind, RenderScene, ShaderParam, SkinnedInstance,
    StandardMaterial, Vertex, shapes,
};

/// The dissolve hooks (`assets/shaders/dissolve.wgsl`).
const DISSOLVE_WGSL: &str = include_str!("../../../assets/shaders/dissolve.wgsl");
/// The grass hooks (`assets/shaders/grass.wgsl`).
const GRASS_WGSL: &str = include_str!("../../../assets/shaders/grass.wgsl");

fn param(name: &str, kind: ParamKind, default: [f32; 4]) -> ShaderParam {
    ShaderParam {
        name: name.into(),
        kind,
        default,
    }
}

/// The dissolve shader: `amount` (0..1), noise `scale`, `edgeWidth`, `edgeColor`.
fn dissolve_shader() -> MaterialShader {
    MaterialShader {
        name: "dissolve".into(),
        code: DISSOLVE_WGSL.into(),
        params: vec![
            param("amount", ParamKind::Float, [0.0; 4]),
            param("scale", ParamKind::Float, [3.0, 0.0, 0.0, 0.0]),
            param("edgeWidth", ParamKind::Float, [0.08, 0.0, 0.0, 0.0]),
            param("edgeColor", ParamKind::Vec3, [4.0, 1.6, 0.4, 0.0]),
        ],
        mode: Default::default(),
    }
}

/// The grass shader: `wind` (xz, metres at the tip), `speed`, `waveScale`,
/// blade `height` above its root at local y `base`, `tip` colour.
fn grass_shader() -> MaterialShader {
    MaterialShader {
        name: "grass".into(),
        code: GRASS_WGSL.into(),
        params: vec![
            param("wind", ParamKind::Vec2, [0.22, 0.08, 0.0, 0.0]),
            param("speed", ParamKind::Float, [2.2, 0.0, 0.0, 0.0]),
            param("waveScale", ParamKind::Float, [0.9, 0.0, 0.0, 0.0]),
            param("height", ParamKind::Float, [0.7, 0.0, 0.0, 0.0]),
            param("base", ParamKind::Float, [0.0; 4]),
            param("tip", ParamKind::Vec3, [0.75, 0.85, 0.35, 0.0]),
        ],
        mode: Default::default(),
    }
}

/// A grass blade: a tapering quad from the root (y 0) to `height`,
/// facing +z, split in three for the bend.
fn blade(height: f32, width: f32) -> MeshData {
    let mut vertices = Vec::new();
    let mut indices = Vec::new();
    let rows = 4;
    for r in 0..rows {
        let t = r as f32 / (rows - 1) as f32;
        let w = width * (1.0 - t * 0.85) * 0.5;
        for side in [-1.0f32, 1.0] {
            vertices.push(Vertex {
                tangent: [0.0; 4],
                position: [side * w, t * height, 0.0],
                normal: [0.0, 0.3, 1.0],
                uv: [side * 0.5 + 0.5, 1.0 - t],
                ..Default::default()
            });
        }
    }
    for r in 0..rows - 1 {
        let a = r * 2;
        indices.extend_from_slice(&[a, a + 1, a + 3, a, a + 3, a + 2]);
    }
    MeshData { vertices, indices }
}

fn hook_shader(name: &str, code: &str, params: Vec<ShaderParam>) -> MaterialShader {
    MaterialShader {
        name: name.into(),
        code: code.into(),
        params,
        mode: Default::default(),
    }
}

/// The eye-and-facing hook: red where `h.eye` is the camera (`p.eye`),
/// green on a front face, blue on a back face.
fn eye_front_shader() -> MaterialShader {
    hook_shader(
        "eye-front",
        "fn surface_color(h: Hook, p: Params, c: vec4<f32>) -> vec4<f32> {
  let at_eye = 1.0 - clamp(length(h.eye - p.eye) * 4.0, 0.0, 1.0);
  return vec4<f32>(at_eye, select(0.0, 1.0, h.front > 0.0), select(0.0, 1.0, h.front < 0.0), 1.0);
}
",
        vec![ShaderParam {
            name: "eye".into(),
            kind: ParamKind::Vec3,
            default: [0.0; 4],
        }],
    )
}

/// The screen-AO hook: `4 (1 - screen_ao)` in red, unlit.
fn screen_ao_hook_shader() -> MaterialShader {
    hook_shader(
        "screen-ao",
        "fn surface_color(h: Hook, p: Params, c: vec4<f32>) -> vec4<f32> {
  return vec4<f32>(clamp((1.0 - screen_ao(h.world)) * 4.0, 0.0, 1.0), 0.0, 0.0, 1.0);
}
",
        Vec::new(),
    )
}

/// A material shader that moves a mesh by `offset` (world units), ripples
/// it along its normal by `bulge` travelling up it, and paints bands of
/// `stripe` up its height: on skinned meshes, with shadows and the prepass.
fn ripple_shader() -> MaterialShader {
    MaterialShader {
        name: "ripple".into(),
        code: "fn vertex_offset(h: Hook, p: Params) -> vec3<f32> {
  let wave = sin(h.local.y * 9.0 - h.time * 4.0) * p.bulge;
  return h.normal * wave + p.offset;
}
fn surface_color(h: Hook, p: Params, c: vec4<f32>) -> vec4<f32> {
  let band = step(0.5, fract(h.local.y * 2.5));
  return vec4<f32>(mix(c.rgb, p.stripe, band * 0.7), c.a);
}
"
        .into(),
        params: vec![
            param("offset", ParamKind::Vec3, [0.0; 4]),
            param("bulge", ParamKind::Float, [0.0; 4]),
            param("stripe", ParamKind::Vec3, [0.95, 0.85, 0.2, 0.0]),
        ],
        mode: Default::default(),
    }
}

/// The camera, which the eye hook's card is told of.
const EYE: Vec3 = Vec3::new(0.0, 4.2, 9.0);

/// Material shader hooks, on a patch of meadow under the default sun and
/// sky at tick 45:
/// - in the middle, a gold sphere and a teal cube dissolving by noise
///   (`surface_color` with an alpha test, amounts 0.35 and 0.6, the
///   glowing edge), a red sphere with the shader at amount 0, and in
///   front 900 grass blades bending in the wind (`vertex_offset` on
///   `h.time`);
/// - on the right, a blue sphere and a thin panel facing the sun cut by
///   a full custom shader (`mode full`, og-render's
///   `example_full_shader`): its own vertex and fragment entries, which
///   the shadow passes draw through too, so their shadows on the ground
///   are cut the same way;
/// - in front on the right, a ground tile showing the screen AO the
///   hook reads (`screen_ao(h.world)`: red where occluded) round a grey
///   block standing on it;
/// - in front on the left, a skinned tentacle drawn by a shader that
///   ripples, bulges and bands it and lifts it out of the ground
///   (`vertex_offset` on a skinned mesh: its shadow, the prepass and the
///   AO follow the displaced surface), outlined;
/// - at the back on the left, two double-sided unlit cards painted by
///   `h.eye` and `h.front`: red where the hook's eye is the camera's
///   position, green on a front face, blue on a back face (the left card
///   faces the camera, yellow; the right one is turned away, magenta).
pub(super) fn materials_hooks(g: &mut GfxScene) -> Result<(), String> {
    let mut scene = RenderScene::new();
    terrain(&mut scene, 60.0);
    let dissolve = scene.add_shader(dissolve_shader());
    let grass = scene.add_shader(grass_shader());
    let sphere = scene.add_mesh(shapes::sphere(48, 32));
    let cube = scene.add_mesh(shapes::cuboid(Vec3::splat(1.4)));
    let hooked = |scene: &mut RenderScene, color: Vec3, amount: f32| {
        let m = scene.add_standard_material(StandardMaterial {
            color,
            roughness: 0.45,
            alphaTest: 0.5,
            side: 2,
            ..Default::default()
        });
        scene.set_material_shader(m, Some(dissolve));
        scene.set_shader_param(m, "amount", &[amount]);
        m
    };
    let gold = hooked(&mut scene, Vec3::new(0.9, 0.62, 0.2), 0.35);
    let teal = hooked(&mut scene, Vec3::new(0.15, 0.55, 0.6), 0.6);
    let whole = hooked(&mut scene, Vec3::new(0.7, 0.2, 0.25), 0.0);
    scene.add_instance(
        sphere,
        gold,
        Mat4::from_translation(Vec3::new(-2.2, 1.2, -1.0)) * Mat4::from_scale(Vec3::splat(2.0)),
    );
    scene.add_instance(
        cube,
        teal,
        Mat4::from_translation(Vec3::new(0.4, 0.9, -2.5)) * Mat4::from_rotation_y(0.6),
    );
    scene.add_instance(
        sphere,
        whole,
        Mat4::from_translation(Vec3::new(2.6, 0.9, -1.5)) * Mat4::from_scale(Vec3::splat(1.6)),
    );
    let blade_mesh = scene.add_mesh(blade(0.7, 0.07));
    let blade_mat = scene.add_standard_material(StandardMaterial {
        color: Vec3::new(0.3, 0.55, 0.16),
        roughness: 0.8,
        side: 2,
        ..Default::default()
    });
    scene.set_material_shader(blade_mat, Some(grass));
    let mut k = 0u32;
    let mut rnd = || {
        k = k.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (k >> 8) as f32 / 16_777_216.0
    };
    for i in 0..900 {
        let x = -4.5 + (i % 30) as f32 * 0.3 + (rnd() - 0.5) * 0.25;
        let z = 0.4 + (i / 30) as f32 * 0.12 + (rnd() - 0.5) * 0.1;
        let s = 0.7 + rnd() * 0.6;
        scene.add_instance(
            blade_mesh,
            blade_mat,
            Mat4::from_translation(Vec3::new(x, 0.0, z))
                * Mat4::from_rotation_y((rnd() - 0.5) * 1.6)
                * Mat4::from_scale(Vec3::splat(s)),
        );
    }
    // The full custom shader's dissolve.
    let full = scene.add_shader(og_render::example_full_shader());
    let cut = scene.add_standard_material(StandardMaterial {
        color: Vec3::new(0.2, 0.45, 0.9),
        roughness: 0.4,
        alphaTest: 0.5,
        side: 2,
        ..Default::default()
    });
    scene.set_material_shader(cut, Some(full));
    scene.set_shader_param(cut, "amount", &[0.45]);
    scene.add_instance(
        sphere,
        cut,
        Mat4::from_scale_rotation_translation(
            Vec3::splat(1.2),
            Quat::IDENTITY,
            Vec3::new(5.0, 1.3, -1.4),
        ),
    );
    // Thin, square to the sun: its holes are its shadow's.
    let panel = scene.add_mesh(shapes::cuboid(Vec3::new(2.2, 2.4, 0.06)));
    scene.add_instance(
        panel,
        cut,
        Mat4::from_rotation_translation(Quat::from_rotation_y(2.21), Vec3::new(6.2, 1.25, -3.8)),
    );
    // The screen AO's tile and the block it shows occluding.
    let ao = scene.add_shader(screen_ao_hook_shader());
    let tile = scene.add_standard_material(StandardMaterial {
        unlit: 1,
        ..Default::default()
    });
    scene.set_material_shader(tile, Some(ao));
    let floor = scene.add_mesh(shapes::plane(2.8, 1.0));
    scene.add_instance(
        floor,
        tile,
        Mat4::from_translation(Vec3::new(6.0, 0.01, 2.2)),
    );
    let block = scene.add_mesh(shapes::cuboid(Vec3::splat(0.8)));
    let grey = scene.add_standard_material(StandardMaterial {
        color: Vec3::splat(0.6),
        roughness: 0.9,
        ..Default::default()
    });
    scene.add_instance(
        block,
        grey,
        Mat4::from_translation(Vec3::new(6.0, 0.4, 2.2)),
    );
    // The rippling tentacle, its root sunk the 0.4 (of its length) the
    // shader lifts it.
    let ripple = scene.add_shader(ripple_shader());
    let flesh = scene.add_standard_material(StandardMaterial {
        color: Vec3::new(0.42, 0.1, 0.2),
        roughness: 0.4,
        outlineWidth: 2.0,
        outlineColor: Vec3::new(0.05, 0.02, 0.04),
        ..Default::default()
    });
    scene.set_material_shader(flesh, Some(ripple));
    scene.set_shader_param(flesh, "offset", &[0.0, 0.4, 0.0]);
    scene.set_shader_param(flesh, "bulge", &[0.05]);
    scene.set_shader_param(flesh, "stripe", &[0.1, 0.02, 0.05]);
    let (mesh, skin) = tentacle();
    let mesh = scene.add_skinned_mesh(mesh, skin);
    let size = 1.0;
    scene.objects.joint_palettes.push(bend_palette(0.2, 0.3));
    scene.objects.skinned_instances.push(SkinnedInstance::new(
        mesh,
        flesh,
        Mat4::from_translation(Vec3::new(-6.4, -0.4 * size, 0.0))
            * Mat4::from_rotation_y(0.6)
            * Mat4::from_scale(Vec3::splat(size)),
        0,
    ));
    // The eye and facing cards.
    let painted = scene.add_shader(eye_front_shader());
    let card_material = scene.add_standard_material(StandardMaterial {
        unlit: 1,
        side: 2,
        ..Default::default()
    });
    scene.set_material_shader(card_material, Some(painted));
    scene.set_shader_param(card_material, "eye", &EYE.to_array());
    let card = scene.add_mesh(shapes::plane_xy(1.4, 1.4));
    scene.add_instance(
        card,
        card_material,
        Mat4::from_translation(Vec3::new(-5.6, 1.0, -2.0)) * Mat4::from_rotation_y(0.5),
    );
    scene.add_instance(
        card,
        card_material,
        Mat4::from_translation(Vec3::new(-4.2, 1.0, -4.2)) * Mat4::from_rotation_y(3.6),
    );
    scene.frame.tick = 45;
    scene.frame.camera = Camera {
        position: EYE,
        target: Vec3::new(0.0, 0.6, -1.0),
        ..Default::default()
    };
    g.scene = scene;
    Ok(())
}
