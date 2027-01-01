//! `skeleton` of a model import: a body of round posts gets the bones it
//! shows, each post follows its own, and what shows no skeleton is refused.
use glam::DVec3;
use og_cook::cook::asset::{self, Edit};
use serde_json::{Value, json};
use std::collections::BTreeMap;

#[derive(Default)]
pub(super) struct Posts {
    points: Vec<[f32; 3]>,
    normals: Vec<[f32; 3]>,
    triangles: Vec<[u32; 3]>,
    /// Which post each vertex is of.
    post: Vec<&'static str>,
}

impl Posts {
    pub(super) fn post(
        self,
        name: &'static str,
        from: [f64; 3],
        to: [f64; 3],
        r: [f64; 2],
    ) -> Self {
        self.turned(name, from, to, |t| r[0] + (r[1] - r[0]) * t)
    }

    /// A post as thick as `r` says along it, 0 to 1.
    fn turned(
        mut self,
        name: &'static str,
        from: [f64; 3],
        to: [f64; 3],
        r: impl Fn(f64) -> f64,
    ) -> Self {
        let (a, b) = (DVec3::from(from), DVec3::from(to));
        let way = (b - a).normalize();
        let side = way.any_orthonormal_vector();
        let up = way.cross(side);
        let (rings, round) = (24, 16);
        let base = self.points.len() as u32;
        for i in 0..=rings {
            let t = f64::from(i) / f64::from(rings);
            // Closed to a point at both ends.
            let end = if i == 0 || i == rings { 0.0 } else { 1.0 };
            for k in 0..round {
                let turn = std::f64::consts::TAU * f64::from(k) / f64::from(round);
                let out = side * turn.cos() + up * turn.sin();
                let p = a.lerp(b, t) + out * end * r(t);
                self.points.push(p.as_vec3().to_array());
                self.normals.push(out.as_vec3().to_array());
                self.post.push(name);
            }
        }
        for i in 0..rings {
            for k in 0..round {
                let at = |i: u32, k: u32| base + i * round + k % round;
                self.triangles
                    .push([at(i, k), at(i, k + 1), at(i + 1, k + 1)]);
                self.triangles
                    .push([at(i, k), at(i + 1, k + 1), at(i + 1, k)]);
            }
        }
        self
    }

    pub(super) fn pair(
        self,
        names: [&'static str; 2],
        from: [f64; 3],
        to: [f64; 3],
        r: [f64; 2],
    ) -> Self {
        let other = |p: [f64; 3]| [-p[0], p[1], p[2]];
        self.post(names[0], from, to, r)
            .post(names[1], other(from), other(to), r)
    }

    /// The same shape at another size.
    pub(super) fn sized(mut self, by: f32) -> Self {
        for p in &mut self.points {
            *p = p.map(|v| v * by);
        }
        self
    }

    /// Each triangle with corners of its own.
    pub(super) fn apart(mut self) -> Self {
        let all = self.triangles.as_flattened().to_vec();
        self.points = all.iter().map(|&i| self.points[i as usize]).collect();
        self.normals = all.iter().map(|&i| self.normals[i as usize]).collect();
        self.triangles = (0..all.len() as u32 / 3)
            .map(|t| [3 * t, 3 * t + 1, 3 * t + 2])
            .collect();
        self
    }

    pub(super) fn glb(&self) -> Vec<u8> {
        let mut bytes: Vec<u8> = Vec::new();
        let mut views = Vec::new();
        for data in [
            bytemuck::cast_slice::<_, u8>(&self.points),
            bytemuck::cast_slice(&self.normals),
            bytemuck::cast_slice(&self.triangles),
        ] {
            views.push(json!({"buffer":0,"byteOffset":bytes.len(),"byteLength":data.len()}));
            bytes.extend_from_slice(data);
        }
        let ends = |pick: fn(f32, f32) -> f32| {
            [0, 1, 2].map(|k| self.points.iter().map(|p| p[k]).reduce(pick).unwrap())
        };
        let n = self.points.len();
        let doc = json!({
            "asset":{"version":"2.0"},
            "buffers":[{"byteLength":bytes.len()}],"bufferViews":views,
            "accessors":[
                {"bufferView":0,"componentType":5126,"count":n,"type":"VEC3","min":ends(f32::min),"max":ends(f32::max)},
                {"bufferView":1,"componentType":5126,"count":n,"type":"VEC3"},
                {"bufferView":2,"componentType":5125,"count":self.triangles.len()*3,"type":"SCALAR"}],
            "meshes":[{"primitives":[{"attributes":{"POSITION":0,"NORMAL":1},"indices":2}]}],
            "nodes":[{"mesh":0}],"scenes":[{"nodes":[0]}],"scene":0
        });
        pack(&doc, &bytes)
    }

    /// The file `skeleton` makes of it.
    pub(super) fn rigged(&self, spec: Value) -> Result<Vec<u8>, String> {
        let source = self.glb();
        let spec = serde_json::from_value(spec).unwrap();
        let none = |_: &str| Err("one file".to_string());
        let make = || asset::process(&source, &none, Edit::Skeleton(&spec));
        let (glb, _) = make()?;
        assert_eq!(glb, make()?.0, "the same model gives the same bytes");
        Ok(glb)
    }

    fn rig(&self, spec: Value) -> Result<Rigged, String> {
        Ok(Rigged::read(&self.rigged(spec)?, 0))
    }
}

/// A GLB's document and its buffer.
pub(super) fn unpack(glb: &[u8]) -> (Value, &[u8]) {
    let length = u32::from_le_bytes(glb[12..16].try_into().unwrap()) as usize;
    let doc = serde_json::from_slice(&glb[20..20 + length]).unwrap();
    (doc, &glb[28 + length..])
}

pub(super) fn pack(doc: &Value, bin: &[u8]) -> Vec<u8> {
    let mut text = doc.to_string().into_bytes();
    text.resize(text.len().next_multiple_of(4), b' ');
    let word = |n: usize| (n as u32).to_le_bytes();
    let mut out = b"glTF\x02\0\0\0".to_vec();
    out.extend(word(28 + text.len() + bin.len()));
    out.extend(word(text.len()));
    out.extend(b"JSON");
    out.extend(text);
    out.extend(word(bin.len()));
    out.extend(b"BIN\0");
    out.extend(bin);
    out
}

pub(super) struct Rigged {
    /// Each bone's joint.
    joints: BTreeMap<String, DVec3>,
    /// Each vertex's place, and its bones with their shares.
    pub(super) skin: Vec<(DVec3, Vec<(String, f32)>)>,
}

impl Rigged {
    pub(super) fn read(glb: &[u8], mesh: usize) -> Rigged {
        let (doc, bin) = unpack(glb);
        let floats = |accessor: &Value| -> Vec<f32> {
            let a = &doc["accessors"][accessor.as_u64().unwrap() as usize];
            let view = &doc["bufferViews"][a["bufferView"].as_u64().unwrap() as usize];
            let width = match a["type"].as_str().unwrap() {
                "VEC3" => 3,
                "VEC4" => 4,
                _ => 16,
            };
            let at = view["byteOffset"].as_u64().unwrap_or(0) as usize
                + a["byteOffset"].as_u64().unwrap_or(0) as usize;
            let count = a["count"].as_u64().unwrap() as usize * width;
            if a["componentType"] == 5123 {
                (bin[at..at + 2 * count].as_chunks::<2>().0.iter())
                    .map(|b| f32::from(u16::from_le_bytes(*b)))
                    .collect()
            } else {
                (bin[at..at + 4 * count].as_chunks::<4>().0.iter())
                    .map(|b| f32::from_le_bytes(*b))
                    .collect()
            }
        };
        let skin = &doc["skins"][0];
        let names: Vec<String> = (skin["joints"].as_array().unwrap().iter())
            .map(|n| {
                doc["nodes"][n.as_u64().unwrap() as usize]["name"]
                    .as_str()
                    .unwrap()
                    .into()
            })
            .collect();
        let bind = floats(&skin["inverseBindMatrices"]);
        let joints = (names.iter().zip(bind.as_chunks::<16>().0))
            .map(|(n, m)| {
                let m = glam::Mat4::from_cols_array(m).inverse();
                (n.clone(), m.w_axis.truncate().as_dvec3())
            })
            .collect();
        let a = &doc["meshes"][mesh]["primitives"][0]["attributes"];
        let (at, bones, shares) = (
            floats(&a["POSITION"]),
            floats(&a["JOINTS_0"]),
            floats(&a["WEIGHTS_0"]),
        );
        let skin = (at.as_chunks::<3>().0.iter())
            .zip(
                bones
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .zip(shares.as_chunks::<4>().0),
            )
            .map(|(p, (b, w))| {
                let row = (b.iter().zip(w))
                    .filter(|(_, w)| **w > 0.0)
                    .map(|(b, w)| (names[*b as usize].clone(), *w))
                    .collect();
                (glam::Vec3::from(*p).as_dvec3(), row)
            })
            .collect();
        Rigged { joints, skin }
    }

    fn near(&self, bone: &str, at: [f64; 3], within: f64) {
        let is = self.joints[bone];
        assert!(
            is.distance(at.into()) < within,
            "{bone} at {is}, not {at:?}"
        );
    }

    /// Everything where `there` holds follows only bones `own` names.
    pub(super) fn follows(&self, there: impl Fn(DVec3) -> bool, own: &[&str]) {
        let mut seen = 0;
        for (p, row) in self.skin.iter().filter(|v| there(v.0)) {
            seen += 1;
            assert!(
                row.iter().all(|(b, _)| own.contains(&b.as_str())),
                "{p} follows {row:?}"
            );
        }
        assert!(seen > 20);
    }
}

pub(super) fn person(hand: [f64; 3]) -> Posts {
    Posts::default()
        .post("torso", [0., 0.84, 0.], [0., 1.46, 0.], [0.14, 0.14])
        .post("shoulders", [-0.2, 1.42, 0.], [0.2, 1.42, 0.], [0.06, 0.06])
        .post("neck", [0., 1.4, 0.], [0., 1.62, 0.], [0.05, 0.05])
        .post("head", [0., 1.55, 0.01], [0., 1.8, 0.01], [0.09, 0.09])
        .pair(
            ["leftArm", "rightArm"],
            [0.18, 1.43, 0.],
            hand,
            [0.045, 0.035],
        )
        .pair(
            ["leftLeg", "rightLeg"],
            [0.09, 0.95, 0.],
            [0.16, 0.02, 0.],
            [0.075, 0.045],
        )
        .pair(
            ["leftFoot", "rightFoot"],
            [0.16, 0.045, -0.07],
            [0.16, 0.045, 0.17],
            [0.045, 0.04],
        )
}

#[test]
fn a_person_gets_the_humanoid_bones_and_each_limb_its_own() {
    let r = person([0.7, 0.91, 0.]).rig(json!({})).unwrap();
    for bone in ["hips", "spine", "chest", "upperChest", "neck", "head"] {
        assert!(r.joints[bone].x.abs() < 0.02, "{bone}");
    }
    // Its left is at +X, facing +Z.
    r.near("leftUpperArm", [0.18, 1.43, 0.], 0.06);
    r.near("leftLowerArm", [0.40, 1.21, 0.], 0.06);
    r.near("rightHand", [-0.57, 1.04, 0.], 0.06);
    r.near("leftLowerLeg", [0.125, 0.5, 0.], 0.07);
    assert!(r.joints["leftToes"].z > r.joints["leftFoot"].z + 0.05);
    let arm = ["leftUpperArm", "leftLowerArm", "leftHand"];
    r.follows(|p| p.x > 0.4, &arm);
    r.follows(|p| p.x > 0.63, &["leftHand"]);
    r.follows(
        |p| p.y < 0.7 && p.x < 0.0,
        &["rightUpperLeg", "rightLowerLeg", "rightFoot", "rightToes"],
    );
    r.follows(
        |p| (1.0..1.2).contains(&p.y) && p.x.abs() < 0.15,
        &["hips", "spine", "chest", "upperChest"],
    );
}

/// An open mouth leaves air between the chin and the head over it.
#[test]
fn a_jaw_under_an_open_mouth_goes_with_the_head() {
    let r = person([0.7, 0.91, 0.])
        .turned("face", [0., 1.52, 0.13], [0., 1.76, 0.13], |t| {
            if (0.2..0.4).contains(&t) { 0.01 } else { 0.05 }
        })
        .post("tongue", [0., 1.57, 0.12], [0., 1.57, 0.17], [0.006, 0.006])
        .rig(json!({}))
        .unwrap();
    r.follows(|p| p.z > 0.13 && (1.5..1.58).contains(&p.y), &["head"]);
}

/// A bare skeleton's shin is two bones, and cloth hangs as low between and
/// behind the legs.
#[test]
fn loose_cloth_and_bare_shin_bones_are_no_legs() {
    let plain = person([0.7, 0.91, 0.]).rig(json!({})).unwrap();
    let dressed = person([0.7, 0.91, 0.])
        .pair(
            ["leftFibula", "rightFibula"],
            [0.235, 0.46, 0.],
            [0.235, 0.09, 0.],
            [0.03, 0.03],
        )
        .post("loincloth", [0., 0.9, 0.17], [0., 0.12, 0.2], [0.05, 0.05])
        .post("cape", [0., 1.4, -0.2], [0., 0.01, -0.3], [0.05, 0.05])
        .rig(json!({}))
        .unwrap();
    for bone in ["UpperLeg", "LowerLeg", "Foot"] {
        for side in ["left", "right"] {
            let bone = format!("{side}{bone}");
            dressed.near(&bone, plain.joints[&bone].to_array(), 0.07);
        }
    }
}

#[test]
fn a_four_legged_animal_gets_a_leg_at_each_corner() {
    let r = Posts::default()
        .post("trunk", [0., 0.65, -0.5], [0., 0.65, 0.5], [0.14, 0.15])
        .post("neck", [0., 0.7, 0.4], [0., 0.98, 0.65], [0.08, 0.07])
        .post("head", [0., 0.97, 0.58], [0., 0.92, 0.9], [0.08, 0.05])
        .post("tail", [0., 0.7, -0.45], [0., 0.45, -0.85], [0.03, 0.03])
        .pair(
            ["leftFront", "rightFront"],
            [0.09, 0.62, 0.36],
            [0.09, 0., 0.36],
            [0.05, 0.035],
        )
        .pair(
            ["leftHind", "rightHind"],
            [0.09, 0.62, -0.38],
            [0.09, 0., -0.38],
            [0.05, 0.035],
        )
        .rig(json!({}))
        .unwrap();
    r.near("leftFrontToes", [0.09, 0.05, 0.36], 0.07);
    r.near("rightHindToes", [-0.09, 0.05, -0.38], 0.07);
    assert!(r.joints["head"].z > r.joints["chest"].z && r.joints["tail1"].z < r.joints["hips"].z);
    r.follows(
        |p| p.y < 0.35 && p.x > 0.0 && p.z > 0.0,
        &[
            "leftFrontUpperLeg",
            "leftFrontLowerLeg",
            "leftFrontFoot",
            "leftFrontToes",
        ],
    );
}

#[test]
fn an_author_gives_the_bones_of_any_other_shape() {
    let shape = Posts::default()
        .post("stem", [0., 0., 0.], [0., 1., 0.], [0.1, 0.1])
        .post("branch", [0.05, 0.7, 0.], [0.9, 0.7, 0.], [0.05, 0.05]);
    let error = |r: Result<Rigged, String>| r.err().expect("it is refused");
    let e = error(shape.rig(json!({})));
    assert!(e.contains("custom"), "{e}");
    let r = shape
        .rig(json!({"body":"custom","bones":[
            {"name":"stem","head":[0,0,0],"tail":[0,1,0]},
            {"name":"branch","parent":"stem","head":[0.1,0.7,0]},
            {"name":"twig","parent":"branch","head":[0.5,0.7,0],"tail":[0.9,0.7,0]}]}))
        .unwrap();
    r.follows(|p| p.x > 0.7, &["twig"]);
    r.follows(|p| p.y < 0.4, &["stem"]);
}

#[test]
fn a_hand_that_is_one_with_the_hip_is_refused_by_name() {
    let r = person([0.215, 0.66, 0.])
        .post("hips", [0., 0.78, 0.], [0., 0.96, 0.], [0.2, 0.2])
        .rig(json!({}));
    let e = r.err().expect("it is refused");
    assert!(e.contains("left hand") && e.contains("left hip"), "{e}");
}
