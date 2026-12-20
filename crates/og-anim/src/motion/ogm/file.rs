//! The shared contract of og-motion-train's files: the rig, the skeleton,
//! and `og-rig/1` and `og-motion-clip/1` (`og-lmm/1` is [`super::lmm`]).

use std::collections::HashMap;

use serde::Deserialize;

use super::{FPS, Mat3};
use crate::motion::bundle::{BundleError, Tensor, read_safetensors};

/// One leg FootLock solves: its upper and lower bones, its foot, its toe
/// (-1: none, a paw or hoof tip) and the contact channels that plant it.
#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct Leg {
    pub upper: usize,
    pub lower: usize,
    pub foot: usize,
    pub toe: i32,
    pub contacts: Vec<usize>,
}

/// `Rig.runtime_config()`: what the runtime needs of a skeleton family.
#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct RigConfig {
    pub name: String,
    pub joints: Vec<String>,
    pub n_joints: usize,
    /// Joints whose local position and velocity enter the matching features.
    pub feature_feet: Vec<usize>,
    /// Joints with contact labels, in the contact channels' order.
    pub contact_joints: Vec<usize>,
    pub legs: Vec<Leg>,
    /// Style channels; channel 0 is `idle`.
    pub styles: Vec<String>,
    /// FootLock lets go once the body has stretched this far from an anchor, m.
    #[serde(default = "release")]
    pub footlock_release_m: f32,
}

fn release() -> f32 {
    0.22
}

/// A skeleton: per joint its name, parent (-1 at the root, joint 0; every
/// other parent precedes its child), offset from the parent and rest
/// rotation in the parent's frame.
#[derive(Clone, Debug, PartialEq)]
pub struct Skeleton {
    pub names: Vec<String>,
    pub parents: Vec<i32>,
    pub offsets: Vec<[f32; 3]>,
    pub rest: Vec<Mat3>,
}

impl Skeleton {
    pub fn len(&self) -> usize {
        self.parents.len()
    }

    pub fn is_empty(&self) -> bool {
        self.parents.is_empty()
    }

    /// The rest pose in the world (the root at its offset), in f64 as
    /// `Rig.rest_world` computes it: positions and rotations.
    pub fn rest_world(&self) -> (Vec<[f64; 3]>, Vec<[[f64; 3]; 3]>) {
        let n = self.len();
        let mut p = vec![[0.0f64; 3]; n];
        let mut r = vec![[[0.0f64; 3]; 3]; n];
        for j in 0..n {
            let rest = self.rest[j].map(|row| row.map(f64::from));
            let off = self.offsets[j].map(f64::from);
            match self.parents[j] {
                -1 => (r[j], p[j]) = (rest, off),
                q => {
                    let q = q as usize;
                    r[j] = mul64(&r[q], &rest);
                    let d = apply64(&r[q], off);
                    p[j] = [p[q][0] + d[0], p[q][1] + d[1], p[q][2] + d[2]];
                }
            }
        }
        (p, r)
    }

    /// The joint called `name`.
    pub fn joint(&self, name: &str) -> Option<usize> {
        self.names.iter().position(|n| n == name)
    }
}

pub(crate) fn mul64(a: &[[f64; 3]; 3], b: &[[f64; 3]; 3]) -> [[f64; 3]; 3] {
    [0, 1, 2].map(|i| [0, 1, 2].map(|k| a[i][0] * b[0][k] + a[i][1] * b[1][k] + a[i][2] * b[2][k]))
}

pub(crate) fn apply64(a: &[[f64; 3]; 3], v: [f64; 3]) -> [f64; 3] {
    [0, 1, 2].map(|i| a[i][0] * v[0] + a[i][1] * v[1] + a[i][2] * v[2])
}

/// A skeleton family alone (`og-rig/1`).
#[derive(Clone, Debug, PartialEq)]
pub struct RigFile {
    pub family: String,
    pub rig: RigConfig,
    pub skeleton: Skeleton,
}

/// A motion clip on its own skeleton (`og-motion-clip/1`), `frames` frames
/// at `fps`.
#[derive(Clone, Debug, PartialEq)]
pub struct Clip {
    pub family: String,
    pub rig: RigConfig,
    pub skeleton: Skeleton,
    pub name: String,
    pub category: String,
    pub fps: f32,
    pub frames: usize,
    /// `[T]`: the root joint's world position, m.
    pub root: Vec<[f32; 3]>,
    /// `[T*J]`: each joint's absolute local rotation, xyzw (the root's in the world).
    pub local: Vec<[f32; 4]>,
    /// `[T*C]` contact probabilities in the rig's contact order.
    pub contacts: Vec<f32>,
    /// `[T*S]` style weights in the rig's style order.
    pub styles: Vec<f32>,
}

impl Clip {
    /// Its length, s.
    pub fn duration(&self) -> f32 {
        self.frames as f32 / self.fps
    }

    /// Frame `t`'s local rotations.
    pub fn frame(&self, t: usize) -> &[[f32; 4]] {
        let j = self.skeleton.len();
        &self.local[t * j..(t + 1) * j]
    }
}

/// Any of the three formats.
#[derive(Clone, Debug)]
pub enum File {
    Rig(RigFile),
    Clip(Clip),
    Model(Box<super::Lmm>),
}

impl File {
    /// Reads a file of any of the three formats, checked against the contract.
    pub fn parse(bytes: &[u8]) -> Result<File, BundleError> {
        let (tensors, metadata) = read_safetensors(bytes)?;
        let text = metadata
            .get("config")
            .ok_or_else(|| BundleError::Header("no config metadata".into()))?;
        let config: serde_json::Value =
            serde_json::from_str(text).map_err(|e| BundleError::Header(format!("config: {e}")))?;
        let format = config.get("format").and_then(|f| f.as_str()).unwrap_or("");
        let parts = Parts::new(&config, tensors)?;
        Ok(match format {
            "og-rig/1" => File::Rig(RigFile {
                family: parts.family,
                rig: parts.rig,
                skeleton: parts.skeleton,
            }),
            "og-motion-clip/1" => File::Clip(parts.clip(&config)?),
            "og-lmm/1" => File::Model(Box::new(super::Lmm::new(&config, parts)?)),
            other => {
                return Err(BundleError::Header(format!(
                    "config.format is '{other}': og-rig/1, og-motion-clip/1 or og-lmm/1"
                )));
            }
        })
    }

    pub fn format(&self) -> &'static str {
        match self {
            File::Rig(_) => "og-rig/1",
            File::Clip(_) => "og-motion-clip/1",
            File::Model(_) => "og-lmm/1",
        }
    }

    pub fn family(&self) -> &str {
        match self {
            File::Rig(r) => &r.family,
            File::Clip(c) => &c.family,
            File::Model(m) => &m.family,
        }
    }

    pub fn rig(&self) -> &RigConfig {
        match self {
            File::Rig(r) => &r.rig,
            File::Clip(c) => &c.rig,
            File::Model(m) => &m.rig,
        }
    }

    pub fn skeleton(&self) -> &Skeleton {
        match self {
            File::Rig(r) => &r.skeleton,
            File::Clip(c) => &c.skeleton,
            File::Model(m) => &m.skeleton,
        }
    }
}

/// What every format shares, checked: the family, the rig and the
/// skeleton, and the tensors left.
pub(crate) struct Parts {
    pub family: String,
    pub rig: RigConfig,
    pub skeleton: Skeleton,
    pub tensors: HashMap<String, Tensor>,
}

fn bad(m: impl Into<String>) -> BundleError {
    BundleError::Header(m.into())
}

impl Parts {
    fn new(
        config: &serde_json::Value,
        mut tensors: HashMap<String, Tensor>,
    ) -> Result<Parts, BundleError> {
        let family = config
            .get("family")
            .and_then(|f| f.as_str())
            .ok_or_else(|| bad("config.family is not a string"))?
            .to_string();
        let rig: RigConfig = serde_json::from_value(
            config
                .get("rig")
                .cloned()
                .ok_or_else(|| bad("config has no rig"))?,
        )
        .map_err(|e| bad(format!("config.rig: {e}")))?;
        let j = rig.n_joints;
        if rig.joints.len() != j || j == 0 {
            return Err(bad(format!(
                "config.rig names {} joints and counts {j}",
                rig.joints.len()
            )));
        }
        let mut take = |name: &str, shape: &[usize]| -> Result<Vec<f32>, BundleError> {
            let t = tensors
                .remove(name)
                .ok_or_else(|| BundleError::Missing(name.into()))?;
            if t.shape != shape {
                return Err(BundleError::Shape {
                    name: name.into(),
                    expected: shape.to_vec(),
                    found: t.shape,
                });
            }
            Ok(t.data)
        };
        let parents: Vec<i32> = take("skeleton.parents", &[j])?
            .into_iter()
            .map(|p| p as i32)
            .collect();
        let offsets: Vec<[f32; 3]> = take("skeleton.offsets", &[j, 3])?
            .as_chunks::<3>()
            .0
            .to_vec();
        let rest: Vec<Mat3> = take("skeleton.rotations", &[j, 3, 3])?
            .as_chunks::<9>()
            .0
            .iter()
            .map(|m| [[m[0], m[1], m[2]], [m[3], m[4], m[5]], [m[6], m[7], m[8]]])
            .collect();
        for (k, &p) in parents.iter().enumerate() {
            let ok = if k == 0 {
                p == -1
            } else {
                p >= 0 && (p as usize) < k
            };
            if !ok {
                return Err(bad(format!(
                    "skeleton.parents[{k}] is {p}: joint 0 is the root (-1) and every other parent precedes its child"
                )));
            }
        }
        if offsets
            .iter()
            .flatten()
            .chain(rest.iter().flatten().flatten())
            .any(|v| !v.is_finite())
        {
            return Err(bad("the skeleton's offsets or rotations are not finite"));
        }
        let index_ok = |i: usize| i < j;
        let legs_ok = rig.legs.iter().all(|l| {
            [l.upper, l.lower, l.foot].into_iter().all(index_ok)
                && (l.toe == -1 || (l.toe >= 0 && index_ok(l.toe as usize)))
                && l.contacts.iter().all(|&c| c < rig.contact_joints.len())
        });
        if !rig
            .feature_feet
            .iter()
            .chain(&rig.contact_joints)
            .all(|&i| index_ok(i))
            || !legs_ok
            || rig.styles.is_empty()
        {
            return Err(bad(
                "config.rig names a joint or contact channel past the skeleton, or no styles",
            ));
        }
        let skeleton = Skeleton {
            names: rig.joints.clone(),
            parents,
            offsets,
            rest,
        };
        Ok(Parts {
            family,
            rig,
            skeleton,
            tensors,
        })
    }

    pub(crate) fn take(&mut self, name: &str, shape: &[usize]) -> Result<Vec<f32>, BundleError> {
        let t = self
            .tensors
            .remove(name)
            .ok_or_else(|| BundleError::Missing(name.into()))?;
        if t.shape != shape {
            return Err(BundleError::Shape {
                name: name.into(),
                expected: shape.to_vec(),
                found: t.shape,
            });
        }
        Ok(t.data)
    }

    fn clip(mut self, config: &serde_json::Value) -> Result<Clip, BundleError> {
        let text = |k: &str| config.get(k).and_then(|v| v.as_str()).map(str::to_string);
        let name = text("name").ok_or_else(|| bad("config.name is not a string"))?;
        let category = text("category").unwrap_or_default();
        let fps = config
            .get("fps")
            .and_then(|v| v.as_f64())
            .unwrap_or(f64::from(FPS)) as f32;
        if !(fps.is_finite() && fps > 0.0) {
            return Err(bad("config.fps is not a positive number"));
        }
        let frames = self
            .tensors
            .get("motion.root")
            .and_then(|t| t.shape.first().copied())
            .ok_or_else(|| BundleError::Missing("motion.root".into()))?;
        if frames == 0 {
            return Err(bad("the clip has no frames"));
        }
        let (j, c, s) = (
            self.skeleton.len(),
            self.rig.contact_joints.len(),
            self.rig.styles.len(),
        );
        let root = self
            .take("motion.root", &[frames, 3])?
            .as_chunks::<3>()
            .0
            .to_vec();
        let local = self
            .take("motion.local", &[frames, j, 4])?
            .as_chunks::<4>()
            .0
            .to_vec();
        let contacts = self.take("motion.contacts", &[frames, c])?;
        let styles = self.take("motion.styles", &[frames, s])?;
        if root
            .iter()
            .flatten()
            .chain(local.iter().flatten())
            .any(|v| !v.is_finite())
        {
            return Err(bad("the clip's root or rotations are not finite"));
        }
        Ok(Clip {
            family: self.family,
            rig: self.rig,
            skeleton: self.skeleton,
            name,
            category,
            fps,
            frames,
            root,
            local,
            contacts,
            styles,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// A safetensors file of `tensors` (`(name, dtype, shape, values)`)
    /// with `config` as its metadata.
    fn write(
        config: &serde_json::Value,
        tensors: &[(&str, &str, Vec<usize>, Vec<f32>)],
    ) -> Vec<u8> {
        let mut header = serde_json::Map::new();
        header.insert(
            "__metadata__".into(),
            json!({ "config": config.to_string(), "note": "extra" }),
        );
        let mut data = Vec::new();
        for (name, dtype, shape, values) in tensors {
            let start = data.len();
            for v in values {
                match *dtype {
                    "I32" => data.extend((*v as i32).to_le_bytes()),
                    _ => data.extend(v.to_le_bytes()),
                }
            }
            header.insert(
                (*name).into(),
                json!({ "dtype": dtype, "shape": shape, "data_offsets": [start, data.len()] }),
            );
        }
        let mut text = serde_json::Value::Object(header).to_string().into_bytes();
        text.resize(text.len().next_multiple_of(8), b' ');
        let mut out = (text.len() as u64).to_le_bytes().to_vec();
        out.extend(text);
        out.extend(data);
        out
    }

    fn config(format: &str) -> serde_json::Value {
        json!({
            "format": format, "family": "tripod", "name": "sway", "fps": 30, "category": "idle", "source": "extra",
            "rig": {
                "name": "tri3", "joints": ["root", "leg", "foot"], "n_joints": 3, "feature_feet": [2],
                "contact_joints": [2], "styles": ["idle", "loco"],
                "legs": [{ "upper": 0, "lower": 1, "foot": 2, "toe": -1, "contacts": [0] }],
            },
        })
    }

    const ID: [f32; 9] = [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0];

    fn skeleton(parents: [f32; 3]) -> Vec<(&'static str, &'static str, Vec<usize>, Vec<f32>)> {
        vec![
            ("skeleton.parents", "I32", vec![3], parents.to_vec()),
            (
                "skeleton.offsets",
                "F32",
                vec![3, 3],
                vec![0.0, 0.5, 0.0, 0.1, -0.2, 0.3, 0.0, -0.25, 0.0],
            ),
            ("skeleton.rotations", "F32", vec![3, 3, 3], ID.repeat(3)),
            ("extra.tensor", "F32", vec![1], vec![7.0]),
        ]
    }

    fn motion(joints: usize) -> Vec<(&'static str, &'static str, Vec<usize>, Vec<f32>)> {
        let quat = (0..2 * joints)
            .flat_map(|k| [0.0, 0.0, 0.1 * k as f32, 1.0])
            .collect();
        vec![
            (
                "motion.root",
                "F32",
                vec![2, 3],
                vec![0.0, 0.5, 0.0, 0.0, 0.5, 0.04],
            ),
            ("motion.local", "F32", vec![2, joints, 4], quat),
            ("motion.contacts", "F32", vec![2, 1], vec![1.0, 0.25]),
            ("motion.styles", "F32", vec![2, 2], vec![1.0, 0.0, 0.0, 1.0]),
        ]
    }

    #[test]
    fn rig_and_clip_files_read_as_the_contract_writes_them_and_refuse_what_it_forbids() {
        let rig = write(&config("og-rig/1"), &skeleton([-1.0, 0.0, 1.0]));
        let File::Rig(r) = File::parse(&rig).unwrap() else {
            panic!("not a rig")
        };
        assert_eq!((r.family.as_str(), r.rig.name.as_str()), ("tripod", "tri3"));
        assert_eq!(r.skeleton.parents, [-1, 0, 1]);
        assert_eq!(r.skeleton.offsets[1], [0.1, -0.2, 0.3]);
        assert_eq!(r.skeleton.joint("foot"), Some(2));

        let mut tensors = skeleton([-1.0, 0.0, 1.0]);
        tensors.extend(motion(3));
        let File::Clip(c) = File::parse(&write(&config("og-motion-clip/1"), &tensors)).unwrap()
        else {
            panic!("not a clip")
        };
        assert_eq!(
            (c.name.as_str(), c.category.as_str(), c.frames),
            ("sway", "idle", 2)
        );
        assert!((c.duration() - 2.0 / 30.0).abs() < 1e-7);
        assert_eq!(c.root[1], [0.0, 0.5, 0.04]);
        // Frame 1's joints are quaternions 3, 4 and 5 of the [T, J, 4] tensor.
        assert_eq!(c.frame(1)[2], [0.0, 0.0, 0.5, 1.0]);
        assert_eq!((c.contacts[1], &c.styles[2..]), (0.25, &[0.0, 1.0][..]));
        assert_eq!(c.skeleton, r.skeleton);

        // A parent after its child, a clip of another skeleton, another format.
        assert!(File::parse(&write(&config("og-rig/1"), &skeleton([-1.0, 2.0, 0.0]))).is_err());
        let mut short = skeleton([-1.0, 0.0, 1.0]);
        short.extend(motion(2));
        assert!(File::parse(&write(&config("og-motion-clip/1"), &short)).is_err());
        assert!(File::parse(&write(&config("og-rig/2"), &skeleton([-1.0, 0.0, 1.0]))).is_err());
    }
}
