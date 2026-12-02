//! Models the scenes draw: the test assets' glTF models ([`load`]) and the
//! trickster's facing ([`TRICKSTER_TO_Z`]), the kit's pine cooked with its
//! clusters and levels ([`cooked_pine`], native only), and a skinned
//! cylinder of four bones ([`skinned_cylinder`], bent by [`bend_palette`]).

use crate::stage::assets::asset;
use glam::{Mat4, Vec3};
use og_render::gltf::{GltfModel, load_glb};
use og_render::{JointPalette, MeshData, SkinData, Vertex};

/// The yaw that turns trickster.glb towards +Z, the camera's side in the
/// scenes. The asset faces +X: its inverse bind matrices cancel the 90°
/// yaw on its top node (`trickster_Model`), so glTF's rule (a skinned mesh
/// is placed by its joints, never by its node) draws it facing +X, as every
/// animated draw always did; until the unposed draw followed that rule it
/// faced -Z. The hero scenes add their own yaw to this one.
pub const TRICKSTER_TO_Z: f32 = -std::f32::consts::FRAC_PI_2;

/// The test asset `name` (a GLB under `assets/`), loaded.
pub fn load(name: &str) -> Result<GltfModel, String> {
    load_glb(&asset(name)?).map_err(|e| format!("{name}: {e}"))
}

/// The kit's pine's id in [`cooked_pine`]'s bundle.
#[cfg(not(target_arch = "wasm32"))]
pub const PINE: &str = "base/models/pine";

/// The project holding the kit's pine (`assets/kit/pine.glb`) as the model
/// [`PINE`], cooked once per process: clusters for the meshlet path and its
/// mesh levels, its foot moved to the origin, where the wind's bend roots a
/// model.
#[cfg(not(target_arch = "wasm32"))]
pub fn cooked_pine() -> Result<&'static std::path::PathBuf, String> {
    static ROOT: std::sync::OnceLock<Result<std::path::PathBuf, String>> =
        std::sync::OnceLock::new();
    ROOT.get_or_init(|| {
        crate::stage::assets::cook(
            "pine",
            [
                (
                    "assets/models/pine.glb".to_string(),
                    rooted_glb(&asset("kit/pine.glb")?)?,
                ),
                (
                    "content/models/pine.ts".to_string(),
                    b"import {file} from '@origingame/engine/author';export default file.import({kind:'model',source:'assets/models/pine.glb'});".to_vec(),
                ),
            ],
        )
    })
    .as_ref()
    .map_err(Clone::clone)
}

/// A one-mesh GLB `bytes` with its first primitive's positions raised so
/// the lowest stands at y = 0 (the kit's pine is modelled about its
/// middle; og.Model.sway and the meshlet foliage bend a model from its
/// origin). Float positions only; the bounds are written again.
#[cfg(not(target_arch = "wasm32"))]
fn rooted_glb(bytes: &[u8]) -> Result<Vec<u8>, String> {
    let u32_at = |o: usize| u32::from_le_bytes(bytes[o..o + 4].try_into().unwrap()) as usize;
    let json_len = u32_at(12);
    let mut json: serde_json::Value =
        serde_json::from_slice(&bytes[20..20 + json_len]).map_err(|e| e.to_string())?;
    let bin_at = 20 + json_len;
    let mut bin = bytes[bin_at + 8..bin_at + 8 + u32_at(bin_at)].to_vec();
    let pos = json["meshes"][0]["primitives"][0]["attributes"]["POSITION"]
        .as_u64()
        .ok_or("no POSITION")? as usize;
    let acc = json["accessors"][pos].clone();
    if acc["componentType"] != 5126 {
        return Err("positions are not floats".into());
    }
    let view = &json["bufferViews"][acc["bufferView"].as_u64().unwrap_or(0) as usize];
    let stride = view["byteStride"].as_u64().unwrap_or(12) as usize;
    let first = view["byteOffset"].as_u64().unwrap_or(0) as usize
        + acc["byteOffset"].as_u64().unwrap_or(0) as usize;
    let lift = -acc["min"][1].as_f64().ok_or("no bounds")? as f32;
    for k in 0..acc["count"].as_u64().unwrap_or(0) as usize {
        let o = first + k * stride + 4;
        let y = f32::from_le_bytes(bin[o..o + 4].try_into().unwrap()) + lift;
        bin[o..o + 4].copy_from_slice(&y.to_le_bytes());
    }
    for b in ["min", "max"] {
        let y = json["accessors"][pos][b][1].as_f64().unwrap_or(0.0) + lift as f64;
        json["accessors"][pos][b][1] = serde_json::json!(y);
    }
    let mut text = serde_json::to_vec(&json).map_err(|e| e.to_string())?;
    text.resize(text.len().next_multiple_of(4), b' ');
    let total = 12 + 8 + text.len() + 8 + bin.len();
    let mut out = Vec::with_capacity(total);
    out.extend_from_slice(&bytes[0..8]);
    out.extend_from_slice(&(total as u32).to_le_bytes());
    out.extend_from_slice(&(text.len() as u32).to_le_bytes());
    out.extend_from_slice(b"JSON");
    out.extend_from_slice(&text);
    out.extend_from_slice(&(bin.len() as u32).to_le_bytes());
    out.extend_from_slice(b"BIN\0");
    out.extend_from_slice(&bin);
    Ok(out)
}

/// Bones of the skinned cylinder.
const CYLINDER_BONES: usize = 4;
/// Its height (bones split it evenly along +y).
pub const CYLINDER_HEIGHT: f32 = 2.4;

/// A capped cylinder along +y with `rings` rings, skinned to
/// [`CYLINDER_BONES`] bones: each vertex blends the two bones nearest its
/// height.
pub fn skinned_cylinder(radius: f32, rings: u32, sides: u32) -> (MeshData, SkinData) {
    let mut vertices = Vec::new();
    let mut indices = Vec::new();
    let mut joints = Vec::new();
    let mut weights = Vec::new();
    let seg = CYLINDER_HEIGHT / CYLINDER_BONES as f32;
    let skin_at = |y: f32| {
        let f = (y / seg - 0.5).clamp(0.0, (CYLINDER_BONES - 1) as f32);
        let a = (f.floor() as u16).min(CYLINDER_BONES as u16 - 1);
        let b = (a + 1).min(CYLINDER_BONES as u16 - 1);
        let w = f - a as f32;
        ([a, b, 0, 0], [1.0 - w, w, 0.0, 0.0])
    };
    for r in 0..=rings {
        let y = r as f32 / rings as f32 * CYLINDER_HEIGHT;
        for s in 0..=sides {
            let a = s as f32 / sides as f32 * std::f32::consts::TAU;
            let n = Vec3::new(a.cos(), 0.0, a.sin());
            vertices.push(Vertex {
                tangent: [0.0; 4],
                position: [n.x * radius, y, n.z * radius],
                normal: n.to_array(),
                uv: [s as f32 / sides as f32, 1.0 - r as f32 / rings as f32],
                color: [1.0; 4],
            });
            let (j, w) = skin_at(y);
            joints.push(j);
            weights.push(w);
        }
    }
    for r in 0..rings {
        for s in 0..sides {
            let a = r * (sides + 1) + s;
            let b = a + sides + 1;
            indices.extend_from_slice(&[a, b, a + 1, a + 1, b, b + 1]);
        }
    }
    // Caps.
    for (y, up) in [(0.0f32, -1.0f32), (CYLINDER_HEIGHT, 1.0)] {
        let center = vertices.len() as u32;
        vertices.push(Vertex {
            tangent: [0.0; 4],
            position: [0.0, y, 0.0],
            normal: [0.0, up, 0.0],
            uv: [0.5, 0.5],
            color: [1.0; 4],
        });
        let (j, w) = skin_at(y);
        joints.push(j);
        weights.push(w);
        for s in 0..=sides {
            let a = s as f32 / sides as f32 * std::f32::consts::TAU;
            vertices.push(Vertex {
                tangent: [0.0; 4],
                position: [a.cos() * radius, y, a.sin() * radius],
                normal: [0.0, up, 0.0],
                uv: [0.5 + a.cos() * 0.5, 0.5 + a.sin() * 0.5],
                color: [1.0; 4],
            });
            joints.push(j);
            weights.push(w);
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
    (MeshData { vertices, indices }, SkinData { joints, weights })
}

/// The palette that bends the cylinder: each bone turns by `bend` radians
/// about z (and `twist` about y) relative to its parent, at its base.
pub fn bend_palette(bend: f32, twist: f32) -> JointPalette {
    let seg = CYLINDER_HEIGHT / CYLINDER_BONES as f32;
    let mut matrices = Vec::with_capacity(CYLINDER_BONES);
    let mut global = Mat4::IDENTITY;
    for b in 0..CYLINDER_BONES {
        // Bone b's rest frame sits at height b * seg.
        let local = if b == 0 {
            Mat4::from_rotation_y(twist)
        } else {
            Mat4::from_translation(Vec3::Y * seg)
                * Mat4::from_rotation_z(bend)
                * Mat4::from_rotation_y(twist)
        };
        global *= local;
        let inverse_bind = Mat4::from_translation(-Vec3::Y * seg * b as f32);
        matrices.push(global * inverse_bind);
    }
    JointPalette { matrices }
}
