//! The crowds' walker, for the crowd perf scenes (`crowd`) and the crowd
//! frames: thousands of walkers playing one baked walk on the GPU.
//!
//! The walker is a block figure built here: eleven rigid parts (hips,
//! chest, head, two thighs, shins, upper arms and forearms), each a capped
//! cylinder bound to one joint, about 1,900 triangles at full detail, a
//! crowd member's budget in a commercial game's near level. Its walk is
//! baked at 30 frames a second over one second (31 frames, the last a copy
//! of the first).

use super::*;

/// The walker's joints, parents first: (parent, rest offset from it).
const WALKER_JOINTS: [(i32, [f32; 3]); 11] = [
    (-1, [0.0, 0.95, 0.0]),   // 0 hips
    (0, [0.0, 0.12, 0.0]),    // 1 chest
    (1, [0.0, 0.5, 0.0]),     // 2 head (neck base)
    (0, [-0.11, -0.02, 0.0]), // 3 thigh.L
    (3, [0.0, -0.44, 0.0]),   // 4 shin.L
    (0, [0.11, -0.02, 0.0]),  // 5 thigh.R
    (5, [0.0, -0.44, 0.0]),   // 6 shin.R
    (1, [-0.22, 0.44, 0.0]),  // 7 arm.L
    (7, [0.0, -0.3, 0.0]),    // 8 forearm.L
    (1, [0.22, 0.44, 0.0]),   // 9 arm.R
    (9, [0.0, -0.3, 0.0]),    // 10 forearm.R
];

/// Each part: (joint, length down from the joint (up for the chest and
/// head), radius, colour).
const WALKER_PARTS: [(u16, f32, f32, [f32; 4]); 11] = [
    (0, -0.16, 0.16, [0.25, 0.28, 0.42, 1.0]),
    (1, 0.46, 0.17, [0.72, 0.32, 0.22, 1.0]),
    (2, 0.24, 0.11, [0.86, 0.68, 0.55, 1.0]),
    (3, -0.44, 0.075, [0.25, 0.28, 0.42, 1.0]),
    (4, -0.46, 0.065, [0.25, 0.28, 0.42, 1.0]),
    (5, -0.44, 0.075, [0.25, 0.28, 0.42, 1.0]),
    (6, -0.46, 0.065, [0.25, 0.28, 0.42, 1.0]),
    (7, -0.3, 0.055, [0.72, 0.32, 0.22, 1.0]),
    (8, -0.28, 0.048, [0.86, 0.68, 0.55, 1.0]),
    (9, -0.3, 0.055, [0.72, 0.32, 0.22, 1.0]),
    (10, -0.28, 0.048, [0.86, 0.68, 0.55, 1.0]),
];

/// Each joint's rest position in the model (the sum of its offsets).
fn walker_rest() -> [Vec3; 11] {
    let mut at = [Vec3::ZERO; 11];
    for (j, &(parent, offset)) in WALKER_JOINTS.iter().enumerate() {
        let base = if parent < 0 {
            Vec3::ZERO
        } else {
            at[parent as usize]
        };
        at[j] = base + Vec3::from_array(offset);
    }
    at
}

/// The walker's mesh and skin: each part a capped cylinder of `sides`
/// sides and `rings` rings, coloured by its vertex colours, weighted wholly
/// to its joint. `sides` 16 and `rings` 4: about 1,900 triangles.
pub fn walker_mesh(sides: u32, rings: u32) -> (MeshData, SkinData) {
    walker_parts(sides, rings, &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10], false)
}

/// The walker's parts `parts` (indices into its eleven) alone, white when
/// `white` (their material colours them: an outfit, [`crowd_lods_scene`]).
pub fn walker_parts(sides: u32, rings: u32, parts: &[usize], white: bool) -> (MeshData, SkinData) {
    let rest = walker_rest();
    let mut vertices = Vec::new();
    let mut indices = Vec::new();
    let mut joints = Vec::new();
    let mut weights = Vec::new();
    for &part in parts {
        let (joint, length, radius, color) = WALKER_PARTS[part];
        let color = if white { [1.0; 4] } else { color };
        let base = rest[joint as usize];
        let push = |vertices: &mut Vec<Vertex>, p: Vec3, n: Vec3, uv: [f32; 2]| {
            vertices.push(Vertex {
                tangent: [0.0; 4],
                position: p.to_array(),
                normal: n.to_array(),
                uv,
                color,
            });
        };
        let first = vertices.len() as u32;
        for r in 0..=rings {
            let f = r as f32 / rings as f32;
            // Rounded ends: the radius eases in at both ends.
            let round = (1.0 - (2.0 * f - 1.0).powi(4)).max(0.0).sqrt() * 0.35 + 0.65;
            let y = base.y + length * f;
            for s in 0..=sides {
                let a = s as f32 / sides as f32 * std::f32::consts::TAU;
                let n = Vec3::new(a.cos(), 0.0, a.sin());
                push(
                    &mut vertices,
                    Vec3::new(base.x, y, base.z) + n * radius * round,
                    n,
                    [s as f32 / sides as f32, f],
                );
            }
        }
        for r in 0..rings {
            for s in 0..sides {
                let a = first + r * (sides + 1) + s;
                let b = a + sides + 1;
                if length > 0.0 {
                    indices.extend_from_slice(&[a, b, a + 1, a + 1, b, b + 1]);
                } else {
                    indices.extend_from_slice(&[a, a + 1, b, a + 1, b + 1, b]);
                }
            }
        }
        for (y, up) in [
            (base.y, -length.signum()),
            (base.y + length, length.signum()),
        ] {
            let center = vertices.len() as u32;
            push(
                &mut vertices,
                Vec3::new(base.x, y, base.z),
                Vec3::Y * up,
                [0.5, 0.5],
            );
            for s in 0..=sides {
                let a = s as f32 / sides as f32 * std::f32::consts::TAU;
                push(
                    &mut vertices,
                    Vec3::new(
                        base.x + a.cos() * radius * 0.65,
                        y,
                        base.z + a.sin() * radius * 0.65,
                    ),
                    Vec3::Y * up,
                    [0.5 + a.cos() * 0.5, 0.5 + a.sin() * 0.5],
                );
            }
            for s in 0..sides {
                let (p, q) = (center + 1 + s, center + 2 + s);
                if up > 0.0 {
                    indices.extend_from_slice(&[center, q, p]);
                } else {
                    indices.extend_from_slice(&[center, p, q]);
                }
            }
        }
        let added = vertices.len() - joints.len();
        joints.extend(std::iter::repeat_n([joint, 0, 0, 0], added));
        weights.extend(std::iter::repeat_n([1.0, 0.0, 0.0, 0.0], added));
    }
    (MeshData { vertices, indices }, SkinData { joints, weights })
}

/// The walker's palette at phase `p` (0 to 1) of its walk: legs swinging
/// from the hips, knees bending on the back swing, arms swinging against
/// the legs, the hips bobbing twice a stride.
pub fn walker_palette(p: f32) -> Vec<Mat4> {
    let rest = walker_rest();
    let w = p * std::f32::consts::TAU;
    let swing = w.sin() * 0.5;
    let knee = |phase: f32| ((phase.cos() + 1.0) * 0.5).powi(2) * 0.8;
    let local_rot = [
        Mat4::from_rotation_y(w.sin() * 0.08),
        Mat4::from_rotation_y(-w.sin() * 0.12),
        Mat4::IDENTITY,
        Mat4::from_rotation_x(swing),
        Mat4::from_rotation_x(knee(w)),
        Mat4::from_rotation_x(-swing),
        Mat4::from_rotation_x(knee(w + std::f32::consts::PI)),
        Mat4::from_rotation_x(-swing * 0.8) * Mat4::from_rotation_z(-0.12),
        Mat4::from_rotation_x(-0.35),
        Mat4::from_rotation_x(swing * 0.8) * Mat4::from_rotation_z(0.12),
        Mat4::from_rotation_x(-0.35),
    ];
    let bob = Mat4::from_translation(Vec3::Y * ((2.0 * w).cos() * 0.025));
    let mut global = [Mat4::IDENTITY; 11];
    let mut palette = Vec::with_capacity(11);
    for (j, &(parent, offset)) in WALKER_JOINTS.iter().enumerate() {
        let local = Mat4::from_translation(Vec3::from_array(offset)) * local_rot[j];
        global[j] = if parent < 0 {
            bob * local
        } else {
            global[parent as usize] * local
        };
        palette.push(global[j] * Mat4::from_translation(-rest[j]));
    }
    palette
}

/// The walk baked as a clip: `frames` frames over one stride, the last a
/// copy of the first.
pub fn walker_clip(frames: usize) -> og_render::BakedClip {
    let frames = frames.max(2);
    og_render::BakedClip {
        joints: WALKER_JOINTS.len() as u32,
        frames: (0..frames)
            .flat_map(|k| walker_palette(k as f32 / (frames - 1) as f32))
            .collect(),
    }
}

/// Frames of the walker's baked walk.
pub const CROWD_FRAMES: usize = 31;

/// A deterministic hash of `i` to 0..1.
pub(crate) fn unit(i: u32, seed: u32) -> f32 {
    let mut h = i.wrapping_mul(0x9e37_79b9) ^ seed.wrapping_mul(0x85eb_ca6b);
    h = (h ^ (h >> 15)).wrapping_mul(0x2c1b_3c6d);
    h ^= h >> 12;
    (h & 0xff_ffff) as f32 / 16_777_215.0
}
