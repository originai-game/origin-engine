//! The human model `file.model`'s human item is shaped from: GNM Body and
//! its named expressions (Google, Apache-2.0), trimmed to the modes and
//! vertices the engine uses and quantised, one zstd frame. `human.json` in
//! the engine pins its URL, length and SHA256.
//!
//! Unpacked: a little-endian u32, the length of a JSON header; the header,
//! naming each array's place, shape and type; the arrays. `delta16` is
//! og-shape's `human::Modes`, `layer8` its `human::Layer`.
use crate::cook::pinned;
use glam::DVec3;
use og_shape::generators::human::{Donor, Groups, Layer, Model, Modes};
use std::collections::BTreeMap;
use std::sync::OnceLock;

/// The unpacked size no pack exceeds.
const LIMIT: u64 = 256 << 20;

#[derive(serde::Deserialize)]
struct Header {
    arrays: BTreeMap<String, Array>,
    joints: Vec<String>,
    rig_joints: Vec<String>,
    shape_names: Vec<String>,
    groups: Vec<String>,
    head_groups: Vec<String>,
    face_names: Vec<String>,
}

#[derive(serde::Deserialize)]
struct Array {
    at: usize,
    shape: Vec<usize>,
    #[serde(rename = "type")]
    kind: String,
    #[serde(default)]
    steps: Vec<f64>,
}

struct Pack {
    header: Header,
    bytes: Vec<u8>,
    data: usize,
}

impl Pack {
    fn array(&self, name: &str, kind: &str, size: usize) -> Result<(&Array, &[u8]), String> {
        let a = self
            .header
            .arrays
            .get(name)
            .filter(|a| a.kind == kind)
            .ok_or_else(|| format!("no {kind} array '{name}'"))?;
        let bytes = a
            .shape
            .iter()
            .try_fold(size, |n, &d| n.checked_mul(d))
            .and_then(|n| {
                let from = self.data.checked_add(a.at)?;
                self.bytes.get(from..from.checked_add(n)?)
            })
            .ok_or_else(|| format!("'{name}' runs past the end"))?;
        Ok((a, bytes))
    }

    fn read<const N: usize, T>(
        &self,
        name: &str,
        kind: &str,
        from: fn([u8; N]) -> T,
    ) -> Result<Vec<T>, String> {
        let (_, bytes) = self.array(name, kind, N)?;
        Ok(bytes.as_chunks().0.iter().map(|b| from(*b)).collect())
    }

    fn points(&self, name: &str) -> Result<Vec<DVec3>, String> {
        let v = self.read(name, "float32", f32::from_le_bytes)?;
        Ok(v.as_chunks()
            .0
            .iter()
            .map(|p: &[f32; 3]| DVec3::from_array(p.map(f64::from)))
            .collect())
    }

    fn indices(&self, name: &str) -> Result<Vec<u32>, String> {
        self.read(name, "uint16", |b| u32::from(u16::from_le_bytes(b)))
    }

    fn layer(&self, name: &str) -> Result<Layer, String> {
        let (a, bytes) = self.array(name, "layer8", 1)?;
        let [step, zero] = a.steps[..] else {
            return Err(format!("'{name}' has no scale"));
        };
        Ok(Layer {
            bytes: bytes.to_vec(),
            step,
            zero,
        })
    }

    fn modes(&self, name: &str) -> Result<Modes, String> {
        let (a, bytes) = self.array(name, "delta16", 2)?;
        Ok(Modes {
            bytes: bytes.to_vec(),
            steps: a.steps.clone(),
            vertices: a.shape.get(1).copied().unwrap_or(0),
        })
    }
}

/// The digest of the model this engine pins: what a cooked person was made
/// from besides its declaration.
pub(crate) fn digest() -> Result<String, String> {
    Ok(pinned::of_engine("human.json")?.1.sha256)
}

/// The model, read once in a process.
pub(crate) fn model() -> Result<&'static Model, String> {
    static MODEL: OnceLock<Result<Model, String>> = OnceLock::new();
    let found = MODEL.get_or_init(|| {
        let pin = pinned::of_engine("human.json")?.1;
        let path = pinned::blob(&pin.sha256)?;
        pin.install(&path).map_err(|e| {
            format!("the human model is not in the verified cache (offline or download refused): {e}; connect and cook again")
        })?;
        let packed = std::fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        read(&packed).map_err(|e| format!("the human model: {e}"))
    });
    found.as_ref().map_err(String::clone)
}

/// Reads a pack; the reason says what is wrong with it.
fn read(packed: &[u8]) -> Result<Model, String> {
    use std::io::Read;
    let mut bytes = Vec::new();
    ruzstd::decoding::StreamingDecoder::new(packed)
        .map_err(|e| e.to_string())?
        .take(LIMIT)
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    let head = bytes.first_chunk().map_or(0, |b| u32::from_le_bytes(*b)) as usize;
    let header = bytes.get(4..4 + head).ok_or("its header is cut short")?;
    let p = Pack {
        header: serde_json::from_slice(header).map_err(|e| e.to_string())?,
        data: 4 + head,
        bytes,
    };
    let signed = |name| p.read(name, "int16", i16::from_le_bytes);
    let slopes = p.read("girth_slopes", "float64", f64::from_le_bytes)?;
    let body = slopes.len() / 4;
    let unit16 = |v: u32| v as f32 / 65535.0;
    let uvs = |name| -> Result<Vec<[f32; 2]>, String> {
        let v = p.indices(name)?;
        Ok(v.as_chunks()
            .0
            .iter()
            .map(|uv: &[u32; 2]| uv.map(unit16))
            .collect())
    };
    let bits = |name| p.read(name, "uint64", u64::from_le_bytes);
    let model = Model {
        template: p.points("template")?,
        modes: p.modes("modes")?,
        joint_names: p.header.joints.clone(),
        joint_parents: signed("joint_parents")?
            .into_iter()
            .map(|i| usize::try_from(i).ok())
            .collect(),
        joint_template: p.points("joint_template")?,
        joint_modes: p.points("joint_modes")?,
        tall: p.read("tall", "float64", f64::from_le_bytes)?,
        girth_slopes: std::array::from_fn(|i| slopes[i * body..(i + 1) * body].to_vec()),
        joint_backs: p.points("joint_backs")?,
        triangles: p.indices("triangles")?.as_chunks().0.to_vec(),
        body_uvs: uvs("body_uvs")?,
        groups: Groups {
            names: p.header.groups.clone(),
            bits: bits("groups")?,
        },
        head: p.indices("head_vertices")?,
        head_triangles: p.indices("head_triangles")?.as_chunks().0.to_vec(),
        head_uvs: uvs("head_uvs")?,
        head_groups: Groups {
            names: p.header.head_groups.clone(),
            bits: bits("head_groups")?,
        },
        rig_names: p.header.rig_joints.clone(),
        rig_controls: signed("rig_controls")?
            .into_iter()
            .map(|i| usize::try_from(i).unwrap_or(usize::MAX))
            .collect(),
        bones: p
            .read("bones", "uint8", |[b]| u16::from(b))?
            .as_chunks()
            .0
            .to_vec(),
        weights: p
            .indices("weights")?
            .as_chunks()
            .0
            .iter()
            .map(|w: &[u32; 4]| w.map(unit16))
            .collect(),
        shape_names: p.header.shape_names.clone(),
        shapes: p.modes("shapes")?,
        face_names: p.header.face_names.clone(),
        faces: p.modes("faces")?,
        woman: p.modes("woman")?,
        skin: Donor {
            melanin: p.layer("skin_melanin")?,
            blood: p.layer("skin_blood")?,
            shade: p.layer("skin_shade")?,
            relief: p.layer("skin_relief")?,
        },
    };
    model.check()?;
    Ok(model)
}
