//! Skin diagnostics and explicit weight relaxation, before welding/LOD generation. Triangle IDs
//! are source primitive index triples, not the reordered cooked triangles.
//! Probes rotate about bind joints in model axes (+Y up, +Z forward), composed
//! down the hierarchy. They are stress tests, not animations.

use super::{GltfSource, Mat4, Quat, Vec3, node_order};
use crate::cook::{
    anim::Rigs,
    cache::{self, Store},
};
use og_anim::{HumanoidMap, NONE, SkeletonAsset, SkeletonNode, Trs};
use og_bundle::format::Area;
use og_render_data::skin::skin_point;
use std::collections::BTreeMap;
use std::path::Path;

mod relax;

type Weights = (Vec<[u16; 4]>, Vec<[f32; 4]>);
type Repairs = BTreeMap<(usize, usize), Weights>;

struct Binding {
    skin: usize,
    roots: Vec<usize>,
    legs: Option<[(usize, Vec3, Vec3); 2]>,
    bends: Vec<Bend>,
    region: Vec<Option<usize>>,
    poses: Vec<Pose>,
    samples: Vec<Pose>,
}

struct Bend {
    name: String,
    joints: [usize; 2],
    points: [Vec3; 3],
    bind: Mat4,
}

impl Bend {
    // Compare three cross-sections in the plane of the bend. A tapered
    // sleeve may sit off the bone axis throughout: measure its curvature,
    // not just its distance to the elbow. Ignore sparse or partial meshes.
    fn mismatch(&self, positions: &[Vec3], js: &[[u16; 4]], ws: &[[f32; 4]]) -> Option<f32> {
        let [start, pivot, end] = self.points;
        let length = start.distance(end);
        let axis = (end - start).try_normalize()?;
        let middle = (pivot - start).dot(axis) / length;
        let offset = pivot - start.lerp(end, middle);
        let height = offset.length();
        if height < 0.12 * length || !(0.35..=0.65).contains(&middle) {
            return None;
        }
        let normal = offset / height;
        let mut cuts = [vec![], vec![], vec![]];
        for ((&p, joints), weights) in positions.iter().zip(js).zip(ws) {
            let p = self.bind.transform_point3(p) - start;
            let along = p.dot(axis) / length;
            let Some(cut) = [0.2, middle, 0.8]
                .iter()
                .position(|t| (along - t).abs() < 0.07)
            else {
                continue;
            };
            let influence: f32 = joints
                .iter()
                .zip(weights)
                .filter(|(j, _)| self.joints.contains(&(**j as usize)))
                .map(|(_, w)| w)
                .sum();
            if influence > 0.5 {
                cuts[cut].push(p.dot(normal));
            }
        }
        if cuts.iter().any(|cut| cut.len() < 12) {
            return None;
        }
        let [a, b, c] = cuts.map(|mut cut| {
            cut.sort_unstable_by(f32::total_cmp);
            let trim = cut.len() / 20;
            (cut[trim] + cut[cut.len() - 1 - trim]) * 0.5
        });
        let curve = b - (a + (c - a) * ((middle - 0.2) / 0.6));
        (curve.abs() < height * 0.2 && (height - b).abs() > height * 0.4).then_some(height)
    }
}

struct Pose {
    name: String,
    bind: Mat4,
    palette: Vec<Mat4>,
}

impl Pose {
    /// Where a point of the accessor goes. `palette` holds the bind, which a
    /// vertex without weights still needs.
    fn place(&self, p: Vec3, js: &[u16; 4], ws: &[f32; 4]) -> Vec3 {
        skin_point(p, js, ws, &self.palette).unwrap_or_else(|| self.bind.transform_point3(p))
    }
}

struct Probe {
    name: String,
    rotations: Vec<(usize, f32)>,
    lateral: bool,
}

fn topology(parents: &[Option<usize>]) -> (Vec<usize>, Vec<usize>) {
    let mut children = vec![Vec::new(); parents.len()];
    for (i, p) in parents.iter().enumerate() {
        if let Some(p) = p {
            children[*p].push(i);
        }
    }
    fn depth(i: usize, children: &[Vec<usize>], depths: &mut [usize]) -> usize {
        depths[i] = 1 + children[i]
            .iter()
            .map(|&c| depth(c, children, depths))
            .max()
            .unwrap_or(0);
        depths[i]
    }
    let mut depths = vec![0; parents.len()];
    let mut regions = Vec::new();
    let mut probes = Vec::new();
    for root in (0..parents.len()).filter(|&i| parents[i].is_none()) {
        depth(root, &children, &mut depths);
        let mut spine = root;
        loop {
            // Earliest joint breaks equal-length ties, independent of names.
            let next = children[spine]
                .iter()
                .copied()
                .max_by_key(|&c| (depths[c], std::cmp::Reverse(c)));
            let Some(next) = next else { break };
            let branches: Vec<_> = children[spine]
                .iter()
                .copied()
                .filter(|&c| c != next && depths[c] >= 3)
                .collect();
            if !branches.is_empty() {
                probes.extend(branches.iter().copied());
                probes.push(next);
                regions.extend(branches);
            }
            spine = next;
        }
    }
    probes.sort_unstable();
    probes.dedup();
    (regions, probes)
}

fn regions(parents: &[Option<usize>], roots: &[usize]) -> Vec<Option<usize>> {
    (0..parents.len())
        .map(|i| {
            let mut node = Some(i);
            while let Some(i) = node {
                if let Some(r) = roots.iter().position(|&r| r == i) {
                    return Some(r);
                }
                node = parents[i];
            }
            None
        })
        .collect()
}

fn probes(
    map: &HumanoidMap,
    skeleton: &SkeletonAsset,
    joints: &[usize],
    parents: &[Option<usize>],
) -> (Vec<usize>, Vec<Probe>) {
    let roots: Option<Vec<usize>> = [
        "leftUpperArm",
        "rightUpperArm",
        "leftUpperLeg",
        "rightUpperLeg",
    ]
    .iter()
    .map(|r| {
        map.node(r)
            .and_then(|n| joints.iter().position(|&j| j == n as usize))
    })
    .collect();
    if let Some(roots) = roots {
        let poses: &[(&str, &[(&str, f32)])] = &[
            (
                "rightArmForward",
                &[
                    ("rightUpperArm", -70.0),
                    ("rightLowerArm", -40.0),
                    ("leftUpperArm", 10.0),
                ],
            ),
            (
                "leftArmForward",
                &[
                    ("leftUpperArm", -70.0),
                    ("leftLowerArm", -40.0),
                    ("rightUpperArm", 10.0),
                ],
            ),
            (
                "stride",
                &[
                    ("leftUpperLeg", -35.0),
                    ("leftLowerLeg", 30.0),
                    ("rightUpperLeg", 25.0),
                ],
            ),
            // The trailing knee folds behind a running character. A walk
            // alone misses hems weighted to both shins and asymmetric rigs.
            (
                "leftLead",
                &[
                    ("leftUpperLeg", -65.),
                    ("leftLowerLeg", 50.),
                    ("rightUpperLeg", 25.),
                    ("rightLowerLeg", 90.),
                ],
            ),
            (
                "rightLead",
                &[
                    ("rightUpperLeg", -65.),
                    ("rightLowerLeg", 50.),
                    ("leftUpperLeg", 25.),
                    ("leftLowerLeg", 90.),
                ],
            ),
            ("leftHeelUp", &[("leftLowerLeg", 120.), ("leftFoot", 30.)]),
            // A folded shin moves back towards the pelvis. Opposed, nearly
            // straight legs instead put the two cuffs furthest apart.
            (
                "leftSplit",
                &[("leftUpperLeg", -65.), ("rightUpperLeg", 55.)],
            ),
            (
                "rightSplit",
                &[("rightUpperLeg", -65.), ("leftUpperLeg", 55.)],
            ),
            (
                "rightHeelUp",
                &[("rightLowerLeg", 120.), ("rightFoot", 30.)],
            ),
            (
                "tuck",
                &[
                    ("leftUpperLeg", -110.),
                    ("leftLowerLeg", 120.),
                    ("rightUpperLeg", -110.),
                    ("rightLowerLeg", 120.),
                ],
            ),
        ];
        let mut probes: Vec<_> = poses
            .iter()
            .map(|&(name, rotations)| Probe {
                name: name.into(),
                lateral: false,
                rotations: rotations
                    .iter()
                    .filter_map(|(bone, angle)| map.node(bone).map(|j| (j as usize, *angle)))
                    .collect(),
            })
            .collect();
        // The frontal plane loads the armpits and inner seams differently
        // from a forward reach or stride.
        for (name, rotations) in [
            ("leftReach", [("leftUpperArm", -85.), ("leftLowerArm", 95.)]),
            (
                "rightReach",
                [("rightUpperArm", 85.), ("rightLowerArm", -95.)],
            ),
            (
                "wideStance",
                [("leftUpperLeg", 45.), ("rightUpperLeg", -45.)],
            ),
        ] {
            probes.push(Probe {
                name: name.into(),
                lateral: true,
                rotations: rotations
                    .into_iter()
                    .filter_map(|(bone, angle)| map.node(bone).map(|j| (j as usize, angle)))
                    .collect(),
            });
        }
        return (roots, probes);
    }
    let (roots, branches) = topology(parents);
    (
        roots,
        branches
            .into_iter()
            .map(|j| Probe {
                name: match skeleton.nodes[joints[j]].name.as_str() {
                    "" => format!("joint{j}Forward"),
                    name => format!("{name}Forward"),
                },
                lateral: false,
                rotations: vec![(joints[j], -70.0)],
            })
            .collect(),
    )
}

fn longest(points: &[Vec3], t: &[u32]) -> f32 {
    let [a, b, c] = [
        points[t[0] as usize],
        points[t[1] as usize],
        points[t[2] as usize],
    ];
    a.distance(b).max(b.distance(c)).max(c.distance(a))
}

/// Notes include import losses and per-pose triangle IDs on incremental cooks too.
pub(in crate::cook) fn report(
    src: &GltfSource,
    rigs: &Rigs,
    rig: Option<&str>,
) -> Result<Vec<String>, String> {
    let (mut notes, _) = inspect(src, rigs, rig, None, None)?;
    notes.extend(src.skin_notes.iter().cloned());
    Ok(notes)
}

/// Blender can export more than four influences in successive VEC4s. Resolve
/// them before bounds, weld keys, diagnostics and animation see the mesh.
pub(super) fn combine_sets(src: &mut GltfSource) -> Result<(), String> {
    use gltf::Semantic::{Joints, Positions, Weights};
    let mut repairs = Repairs::new();
    for mesh in src.doc.meshes() {
        for prim in mesh.primitives() {
            let sets = prim
                .attributes()
                .filter(|(s, _)| matches!(s, Joints(_) | Weights(_)))
                .count();
            if sets == 0
                || (sets == 2 && prim.get(&Joints(0)).is_some() && prim.get(&Weights(0)).is_some())
            {
                continue;
            }
            let label = format!("mesh {} primitive {}", mesh.index(), prim.index());
            let count = prim
                .get(&Positions)
                .ok_or_else(|| format!("{label}: skin needs positions"))?
                .count();
            let reader = prim.reader(|b| Some(&src.buffers[b.index()].0));
            let mut streams = Vec::new();
            for k in 0..sets.div_ceil(2) as u32 {
                let (Some(j), Some(w)) = (reader.read_joints(k), reader.read_weights(k)) else {
                    return Err(format!(
                        "{label}: expected paired JOINTS_{k} and WEIGHTS_{k}"
                    ));
                };
                let (j, w) = (j.into_u16(), w.into_f32());
                if j.len() != count || w.len() != count {
                    return Err(format!(
                        "{label}: JOINTS_{k} and WEIGHTS_{k} must match {count} positions"
                    ));
                }
                streams.push(j.zip(w));
            }
            let mut joints = Vec::with_capacity(count);
            let mut weights = Vec::with_capacity(count);
            let mut raw = Vec::with_capacity(4 * streams.len());
            let mut reduced = 0;
            let mut worst = 0.0f64;
            let mut worst_vertex = 0;
            for i in 0..count {
                raw.clear();
                for stream in &mut streams {
                    let (js, ws) = stream.next().expect("checked attribute length");
                    for (j, w) in js.into_iter().zip(ws) {
                        if !w.is_finite() || w < 0.0 {
                            return Err(format!("{label} vertex {i}: invalid skin weight {w}"));
                        }
                        if w > 0.0 {
                            raw.push((u32::from(j), f64::from(w)));
                        }
                    }
                }
                let kept = og_shape::mesh::Weights::from_raw(raw.iter().copied());
                if raw.len() > 4 {
                    let lost: f64 = raw
                        .iter()
                        .filter(|(j, _)| !kept.bones.contains(j))
                        .map(|(_, w)| w)
                        .sum();
                    if lost > 0.0 {
                        reduced += 1;
                        let fraction = lost / raw.iter().map(|(_, w)| w).sum::<f64>();
                        if fraction > worst {
                            worst = fraction;
                            worst_vertex = i;
                        }
                    }
                }
                joints.push(kept.bones.map(|j| j as u16));
                weights.push(kept.weights.map(|w| w as f32));
            }
            if reduced > 0 {
                src.influence_losses.push(serde_json::json!({
                    "stage":"fourWeights", "kind":"influenceLoss", "mesh":mesh.index(),
                    "primitive":prim.index(), "vertex":worst_vertex, "discardedFraction":worst,
                    "affectedVertices":reduced, "vertices":count, "sets":streams.len(), "limit":4
                }));
                src.skin_notes.push(format!("warning: skin influences: {label}: kept the strongest four across {} sets on {reduced} of {count} vertices; maximum discarded weight {:.2}%; inspect weights in the source rig",streams.len(),100.0*worst));
            }
            repairs.insert((mesh.index(), prim.index()), (joints, weights));
        }
    }
    replace_weights(src, repairs)
}

pub(in crate::cook) fn repair(
    src: &mut GltfSource,
    rigs: &Rigs,
    rig: Option<&str>,
    cache: Option<&Path>,
) -> Result<(), String> {
    if !src
        .doc
        .nodes()
        .any(|n| n.mesh().is_some() && n.skin().is_some())
    {
        return Err("relaxSkin needs a skinned mesh: export the character with joints and weights, or remove relaxSkin for a rigid model".into());
    }
    let rig_hash = rig.and_then(|id| rigs.maps.get(id).map(|rig| rig.hash));
    let json = serde_json::to_vec(&src.json).map_err(|e| e.to_string())?;
    let rig_part = format!("{rig:?} {rig_hash:?}");
    let mut inputs = vec![json.as_slice(), rig_part.as_bytes()];
    inputs.extend(src.buffers.iter().map(|b| b.0.as_slice()));
    let relaxed = kept(cache, "relax-skin", &inputs, || relax(src, rigs, rig, &[]))?;
    src.skin_rig_hash = rig_hash;
    apply(src, relaxed)
}

/// What `make` found for `inputs`, from the cook's cache when it holds it.
pub(in crate::cook) fn kept(
    cache: Option<&Path>,
    word: &str,
    inputs: &[&[u8]],
    make: impl FnOnce() -> Result<Relaxed, String>,
) -> Result<Relaxed, String> {
    let Some(store) = cache.map(|p| Store::new(p.to_owned())) else {
        return make();
    };
    let key = cache::key(&[Area::Model, Area::Anim], word, inputs);
    if let Some(relaxed) = store
        .action(&key)
        .and_then(|(bytes, _)| Relaxed::from_bytes(&bytes))
    {
        return Ok(relaxed);
    }
    let relaxed = make()?;
    let _ = store.put_action(&key, &relaxed.to_bytes(), &[]);
    Ok(relaxed)
}

/// What relaxing found: its notes, and the weights that replace a primitive's.
pub(in crate::cook) struct Relaxed {
    notes: Vec<String>,
    repairs: Repairs,
}

pub(in crate::cook) fn relax(
    src: &GltfSource,
    rigs: &Rigs,
    rig: Option<&str>,
    clips: &[og_anim::ClipAsset],
) -> Result<Relaxed, String> {
    let (mut notes, repairs) = inspect(src, rigs, rig, Some(clips), None)?;
    notes.retain(|n| n.starts_with("skin relax:"));
    Ok(Relaxed { notes, repairs })
}

pub(in crate::cook) fn apply(src: &mut GltfSource, relaxed: Relaxed) -> Result<(), String> {
    src.skin_notes.extend(relaxed.notes);
    replace_weights(src, relaxed.repairs)
}

type Row = ((usize, usize), Vec<[u16; 4]>, Vec<[u32; 4]>);

impl Relaxed {
    /// For the cook's cache: the weights as their bits, so they come back exact.
    pub(in crate::cook) fn to_bytes(&self) -> Vec<u8> {
        let rows: Vec<Row> = self
            .repairs
            .iter()
            .map(|(&at, (j, w))| {
                (
                    at,
                    j.clone(),
                    w.iter().map(|w| w.map(f32::to_bits)).collect(),
                )
            })
            .collect();
        serde_json::to_vec(&(&self.notes, rows)).expect("plain rows")
    }

    pub(in crate::cook) fn from_bytes(bytes: &[u8]) -> Option<Relaxed> {
        let (notes, rows): (_, Vec<Row>) = serde_json::from_slice(bytes).ok()?;
        let repairs = rows
            .into_iter()
            .map(|(at, j, w)| (at, (j, w.iter().map(|w| w.map(f32::from_bits)).collect())))
            .collect();
        Some(Relaxed { notes, repairs })
    }
}

/// Private accessors leave shared/interleaved/normalized/sparse originals untouched.
fn replace_weights(src: &mut GltfSource, repairs: Repairs) -> Result<(), String> {
    if repairs.is_empty() {
        return Ok(());
    }
    for ((mesh, prim), (joints, weights)) in repairs {
        src.json["meshes"][mesh]["primitives"][prim]["attributes"]
            .as_object_mut()
            .unwrap()
            .retain(|k, _| !k.starts_with("JOINTS_") && !k.starts_with("WEIGHTS_"));
        for (semantic, component, bytes) in [
            ("JOINTS_0", 5123, bytemuck::cast_slice(&joints).to_vec()),
            ("WEIGHTS_0", 5126, bytemuck::cast_slice(&weights).to_vec()),
        ] {
            let buffer = src.buffers.len();
            let views = src.json["bufferViews"].as_array_mut().unwrap();
            let view = views.len();
            views.push(serde_json::json!({"buffer":buffer,"byteLength":bytes.len()}));
            src.json["buffers"]
                .as_array_mut()
                .unwrap()
                .push(serde_json::json!({"byteLength":bytes.len()}));
            src.buffers.push(gltf::buffer::Data(bytes));
            let accessors = src.json["accessors"].as_array_mut().unwrap();
            let accessor = accessors.len();
            accessors.push(
                serde_json::json!({"bufferView":view,"componentType":component,
                "count":joints.len(),"type":"VEC4"}),
            );
            src.json["meshes"][mesh]["primitives"][prim]["attributes"][semantic] =
                serde_json::json!(accessor);
        }
    }
    src.doc = gltf::Document::from_json(
        serde_json::from_value(src.json.clone()).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}

/// Which part of the body each vertex is, where the cook made the skeleton.
fn parts(
    src: &GltfSource,
    mesh: usize,
    prim: usize,
    count: usize,
) -> Result<Option<Vec<u8>>, String> {
    let table = &src.json["meshes"][mesh]["primitives"][prim]["extensions"][super::skeleton::PARTS];
    let Some(accessor) = table["accessor"].as_u64() else {
        return Ok(None);
    };
    let (parts, _) = super::plain::read_accessor(&src.json, &src.buffers, accessor as usize)?;
    if parts.len() != count {
        return Err("skin parts must match POSITION".into());
    }
    Ok(Some(parts.into_iter().map(|p| p as u8).collect()))
}

#[derive(Default)]
pub(super) struct Diagnostics {
    pub issues: Vec<serde_json::Value>,
    pub stretch: Vec<serde_json::Value>,
    pub quantization: Vec<serde_json::Value>,
}

pub(crate) fn rest_skeleton(src: &GltfSource, order: &super::NodeOrder) -> SkeletonAsset {
    let mut skeleton = SkeletonAsset::default();
    let mut nodes: Vec<_> = src.doc.nodes().collect();
    nodes.sort_by_key(|n| order.new_index[n.index()]);
    for (node, row) in nodes.iter().zip(&order.rows) {
        skeleton.nodes.push(SkeletonNode {
            name: node.name().unwrap_or("").into(),
            parent: row.parent,
            mesh: row.mesh,
            rest: Trs::new(
                Vec3::new(row.tx, row.ty, row.tz),
                Quat::from_xyzw(row.rx, row.ry, row.rz, row.rw),
                Vec3::new(row.sx, row.sy, row.sz),
            ),
        });
    }
    skeleton
}

/// What a file's bones were taken for, as the `file.rig` that says so.
pub(super) fn draft(
    map: &HumanoidMap,
    skeleton: &SkeletonAsset,
    rigs: &Rigs,
    rig: Option<&str>,
) -> String {
    let bones: BTreeMap<_, _> = map
        .bones(skeleton)
        .into_iter()
        .filter(|(_, name)| !name.is_empty())
        .collect();
    let mut draft = serde_json::json!({"bones": bones});
    if let Some(rig) = rig.and_then(|id| rigs.maps.get(id)) {
        if let Some(scheme) = &rig.asset.scheme {
            draft["scheme"] = serde_json::json!(scheme);
        }
        for (b, name, _) in &rig.asset.bones {
            if name.is_none() {
                draft["bones"][og_anim::HUMAN_BONES[*b]] = serde_json::Value::Null;
            }
        }
    }
    format!(
        "humanoid ({}, {} roles), rig draft: `import {{file}} from '@origingame/engine/author'; export default file.rig({draft});`",
        map.scheme,
        map.count()
    )
}

pub(super) fn inspect(
    src: &GltfSource,
    rigs: &Rigs,
    rig: Option<&str>,
    repair_clips: Option<&[og_anim::ClipAsset]>,
    mut diagnostics: Option<&mut Diagnostics>,
) -> Result<(Vec<String>, Repairs), String> {
    let repair = repair_clips.is_some();
    if src.doc.skins().next().is_none() {
        return Ok((Vec::new(), BTreeMap::new()));
    }
    let order = node_order(&src.doc, &mut |_| (0, 0)).map_err(|e| e.0)?;
    let mut skeleton = rest_skeleton(src, &order);
    skeleton.human_bones = crate::cook::anim::human_bones(&src.doc, &order.new_index)?;
    // Clips are measured as they play: a raised arm lifts its collarbone.
    skeleton.follows = crate::cook::anim::pose_shapes::read(&src.doc, &order.new_index)
        .map_err(|e| e.0)?
        .follows;
    let mut notes = Vec::new();
    let map = match crate::cook::anim::humanoid(rigs, rig, &skeleton) {
        _ if super::skeleton::beast(src) => HumanoidMap::detect(&SkeletonAsset::default()),
        Ok(map) => map,
        Err(e) if !repair && rig.is_none() => {
            notes.push(format!("warning: {e}"));
            HumanoidMap::detect(&skeleton)
        }
        Err(e) => return Err(e),
    };
    if !repair && !map.is_person() && (map.count() > 0 || !notes.is_empty()) {
        notes.push(draft(&map, &skeleton, rigs, rig));
    }
    let mut repairs = BTreeMap::new();
    let mut bindings: BTreeMap<usize, Vec<Binding>> = BTreeMap::new();
    let frames = if let Some(clips) = repair_clips {
        use crate::cook::anim::STRESS_SAMPLES;
        let mut frames = crate::cook::anim::stress_frames(src, &order.new_index, &skeleton)?;
        for clip in clips {
            let binding = og_anim::bind(&skeleton, clip);
            let mut pose = og_anim::Pose::rest(&skeleton);
            for i in 0..STRESS_SAMPLES {
                let t = clip.duration * i as f32 / (STRESS_SAMPLES - 1) as f32;
                og_anim::sample(&skeleton, clip, &binding, t, NONE, &mut pose);
                skeleton.follow(&mut pose.nodes);
                frames.push((clip.name.clone(), skeleton.model_matrices(&pose.nodes)));
            }
        }
        frames
    } else {
        Vec::new()
    };
    let binds = super::skin_binds(src);
    // A mesh can be instanced with different skins: diagnose each binding.
    let mut seen = std::collections::BTreeSet::new();
    for node in src.doc.nodes() {
        let (Some(mesh), Some(skin)) = (node.mesh(), node.skin()) else {
            continue;
        };
        if !seen.insert((mesh.index(), skin.index())) {
            continue;
        }
        let joints: Vec<_> = skin
            .joints()
            .map(|j| order.new_index[j.index()] as usize)
            .collect();
        let parents: Vec<_> = joints
            .iter()
            .map(|&j| {
                let mut p = skeleton.nodes[j].parent;
                while p != NONE {
                    if let Some(i) = joints.iter().position(|&j| j == p as usize) {
                        return Some(i);
                    }
                    p = skeleton.nodes[p as usize].parent;
                }
                None
            })
            .collect();
        let (roots, poses) = probes(&map, &skeleton, &joints, &parents);
        let region = regions(&parents, &roots);
        let inverse: Vec<_> = skin
            .reader(|b| Some(&src.buffers[b.index()].0))
            .read_inverse_bind_matrices()
            .map(|ms| ms.map(|m| Mat4::from_cols_array_2d(&m)).collect())
            .unwrap_or_else(|| vec![Mat4::IDENTITY; joints.len()]);
        if inverse.len() != joints.len() {
            return Err("inverse bind matrix count differs from joints".into());
        }
        let bind = binds.get(&node.index()).copied().unwrap_or(Mat4::IDENTITY);
        // The node's default TRS need not be its bind pose. The inverse bind
        // locates each pivot in accessor space; the skin bind carries that
        // space into model units (including gltfpack's dequantisation).
        let mut pivots = vec![Vec3::ZERO; skeleton.nodes.len()];
        for (&j, ib) in joints.iter().zip(&inverse) {
            pivots[j] = bind.transform_point3(ib.inverse().transform_point3(Vec3::ZERO));
        }
        // A T-pose arm lies along X. Rotating about X only twists it, so
        // derive its forward swing axis from the actual bind segment.
        let mut axes = vec![Vec3::X; skeleton.nodes.len()];
        for (start, end) in [
            ("leftUpperArm", "leftLowerArm"),
            ("leftLowerArm", "leftHand"),
            ("rightUpperArm", "rightLowerArm"),
            ("rightLowerArm", "rightHand"),
        ] {
            if let (Some(a), Some(b)) = (map.node(start), map.node(end)) {
                let (a, b) = (a as usize, b as usize);
                if joints.contains(&a) && joints.contains(&b) {
                    axes[a] = Vec3::Z.cross(pivots[b] - pivots[a]).normalize_or(Vec3::X);
                }
            }
        }
        let poses = poses
            .into_iter()
            .map(|pose| {
                let mut delta = vec![Mat4::IDENTITY; skeleton.nodes.len()];
                for (i, n) in skeleton.nodes.iter().enumerate() {
                    let angle = pose
                        .rotations
                        .iter()
                        .find(|(j, _)| *j == i)
                        .map_or(0.0, |(_, a)| *a);
                    let pivot = pivots[i];
                    let axis = if pose.lateral { Vec3::Z } else { axes[i] };
                    let local = Mat4::from_translation(pivot)
                        * Mat4::from_axis_angle(axis, angle.to_radians())
                        * Mat4::from_translation(-pivot);
                    delta[i] = if n.parent == NONE {
                        local
                    } else {
                        delta[n.parent as usize] * local
                    };
                }
                Pose {
                    name: pose.name,
                    bind,
                    palette: joints.iter().map(|&j| delta[j] * bind).collect(),
                }
            })
            .collect();
        let lower = |knee, ankle| {
            let k = map.node(knee)? as usize;
            let a = map.node(ankle)? as usize;
            let limb = region[joints.iter().position(|&j| j == k)?]?;
            // Use the whole leg's axis: bent bind knees would otherwise
            // slice through the front of a continuous garment.
            let hip = pivots[joints[roots[limb]]];
            let axis = (pivots[a] - hip).try_normalize()?;
            let knee = hip + axis * (pivots[k] - hip).dot(axis);
            joints.contains(&a).then_some((limb, knee, pivots[a]))
        };
        let legs = lower("leftLowerLeg", "leftFoot")
            .zip(lower("rightLowerLeg", "rightFoot"))
            .filter(|(left, right)| left.0 != right.0)
            .map(|(left, right)| [left, right]);
        let bends = [
            ("left elbow", "leftUpperArm", "leftLowerArm", "leftHand"),
            ("right elbow", "rightUpperArm", "rightLowerArm", "rightHand"),
            ("left knee", "leftUpperLeg", "leftLowerLeg", "leftFoot"),
            ("right knee", "rightUpperLeg", "rightLowerLeg", "rightFoot"),
        ]
        .into_iter()
        .filter_map(|(label, a, b, c)| {
            let index = |role| {
                let node = map.node(role)? as usize;
                joints.iter().position(|&j| j == node)
            };
            let [i, j, k] = [index(a)?, index(b)?, index(c)?];
            Some(Bend {
                name: format!("{label} '{}'", skeleton.nodes[joints[j]].name),
                joints: [i, j],
                points: [i, j, k].map(|n| pivots[joints[n]]),
                bind,
            })
        })
        .collect();
        bindings.entry(mesh.index()).or_default().push(Binding {
            skin: skin.index(),
            roots,
            legs,
            bends,
            region,
            poses,
            samples: frames
                .iter()
                .map(|(clip, frame)| Pose {
                    name: clip.clone(),
                    bind,
                    palette: joints
                        .iter()
                        .zip(&inverse)
                        .map(|(&j, ib)| frame[j] * *ib)
                        .collect(),
                })
                .collect(),
        });
    }
    // Places that vertices of two primitives share.
    let mut seams = std::collections::BTreeSet::new();
    if repair {
        let mut first = BTreeMap::new();
        for mesh in src.doc.meshes() {
            let pose = bindings.get(&mesh.index()).and_then(|b| b[0].poses.first());
            let Some(pose) = pose else { continue };
            for prim in mesh.primitives() {
                let reader = prim.reader(|b| Some(&src.buffers[b.index()].0));
                for p in reader.read_positions().into_iter().flatten() {
                    let (at, own) = (relax::place(p.into(), pose), (mesh.index(), prim.index()));
                    if *first.entry(at).or_insert(own) != own {
                        seams.insert(at);
                    }
                }
            }
        }
    }
    for mesh in src.doc.meshes() {
        let Some(bindings) = bindings.get(&mesh.index()) else {
            continue;
        };
        for prim in mesh
            .primitives()
            .filter(|p| p.mode() == gltf::mesh::Mode::Triangles)
        {
            let reader = prim.reader(|b| Some(&src.buffers[b.index()].0));
            let (Some(p), Some(j), Some(w)) = (
                reader.read_positions(),
                reader.read_joints(0),
                reader.read_weights(0),
            ) else {
                continue;
            };
            let positions: Vec<_> = p.map(Vec3::from).collect();
            let mut js: Vec<_> = j.into_u16().collect();
            let mut ws: Vec<_> = w.into_f32().collect();
            let indices: Vec<_> = reader
                .read_indices()
                .map(|i| i.into_u32().collect())
                .unwrap_or_else(|| (0..positions.len() as u32).collect());
            if js.len() != positions.len()
                || ws.len() != positions.len()
                || bindings
                    .iter()
                    .any(|b| js.iter().flatten().any(|&j| j as usize >= b.region.len()))
                || indices.iter().any(|&i| i as usize >= positions.len())
            {
                return Err("skin vertex attributes or indices out of range".into());
            }
            let made = parts(src, mesh.index(), prim.index(), positions.len())?;
            if repair {
                // Weights made elsewhere are held to what shows from afar;
                // the cook's own to all that shows.
                let floor = match (&made, bindings.first().and_then(|b| b.poses.first())) {
                    (Some(_), Some(pose)) => least_seen(&positions, pose),
                    _ => FLOOR,
                };
                let mut palettes: Vec<_> = bindings.iter().flat_map(|b| &b.poses).collect();
                // Solve ordinary reach before extreme poses. A single expanded
                // neighbourhood can otherwise spoil the walk and reject every pass.
                let ordinary: Vec<_> = palettes
                    .iter()
                    .copied()
                    .filter(|p| {
                        !matches!(
                            p.name.as_str(),
                            "leftLead"
                                | "rightLead"
                                | "leftHeelUp"
                                | "rightHeelUp"
                                | "leftSplit"
                                | "rightSplit"
                                | "tuck"
                        )
                    })
                    .collect();
                let original = (js.clone(), ws.clone());
                let one = vec![0; positions.len()];
                let parts = made.as_ref().unwrap_or(&one);
                // Armour goes whole with its one bone, and so does what is sewn to it.
                let plates = super::cloth::plates(src, &prim, positions.len())?;
                let plates: std::collections::BTreeSet<_> = (positions.iter().zip(plates))
                    .filter(|(_, plate)| *plate)
                    .filter_map(|(&p, _)| Some(relax::place(p, bindings[0].poses.first()?)))
                    .collect();
                if made.is_none()
                    && let [binding] = bindings.as_slice()
                    && let Some(legs) = binding.legs
                {
                    relax::separate_cuffs(&positions, &indices, binding, legs, parts, &js, &mut ws);
                }
                if made.is_none() && ordinary.len() != palettes.len() {
                    relax::relax(
                        &positions,
                        &indices,
                        parts,
                        &ordinary,
                        &plates,
                        (&mut js, &mut ws),
                    );
                }
                // Keep poses that expose distinct failures. A single worst
                // frame misses the other side of a roll or alternating gait.
                for binding in bindings {
                    for clip in binding.samples.chunks(crate::cook::anim::STRESS_SAMPLES) {
                        let mut covered = std::collections::BTreeSet::new();
                        for pose in clip {
                            let before = covered.len();
                            covered.extend(
                                stretched(&positions, &indices, &js, &ws, pose, floor)
                                    .into_iter()
                                    .map(|t| t.0),
                            );
                            if covered.len() > before {
                                palettes.push(pose);
                            }
                        }
                    }
                }
                if made.is_some() {
                    // At another primitive's vertex too, or the two would part.
                    let hold = &seams | &plates;
                    // Easing one pose can strain another that held before.
                    for _ in 0..8 {
                        relax::project(
                            &positions,
                            &indices,
                            parts,
                            &palettes,
                            &hold,
                            floor,
                            (&mut js, &mut ws),
                        );
                        let held = palettes.len();
                        for pose in bindings.iter().flat_map(|b| &b.samples) {
                            let most = most_stretched(&positions, &indices, &js, &ws, pose);
                            if most
                                .is_some_and(|(_, bind, now)| now > stretch_threshold(bind, floor))
                                && !palettes[..held].iter().any(|p| std::ptr::eq(*p, pose))
                            {
                                palettes.push(pose);
                            }
                        }
                        if palettes.len() == held {
                            break;
                        }
                    }
                } else {
                    relax::relax(
                        &positions,
                        &indices,
                        parts,
                        &palettes,
                        &plates,
                        (&mut js, &mut ws),
                    );
                }
                let changed = js
                    .iter()
                    .zip(&ws)
                    .zip(original.0.iter().zip(&original.1))
                    .filter(|(a, b)| a != b)
                    .count();
                let remaining: usize = palettes
                    .iter()
                    .map(|p| stretched(&positions, &indices, &js, &ws, p, floor).len())
                    .sum();
                let clips = bindings
                    .iter()
                    .flat_map(|b| &b.samples)
                    .filter_map(|p| {
                        let (_, bind, posed) = most_stretched(&positions, &indices, &js, &ws, p)?;
                        Some((posed / bind, &p.name))
                    })
                    .max_by(|a, b| a.0.total_cmp(&b.0))
                    .map_or(String::new(), |(ratio, clip)| {
                        format!("; largest edge stretch in its clips {ratio:.2}x, in '{clip}'")
                    });
                notes.push(format!("skin relax: mesh {} primitive {}: {changed} of {} vertices reweighted; {remaining} remaining stretched triangles across {} probe poses{clips}", mesh.index(), prim.index(), positions.len(), palettes.len()));
                if changed > 0 {
                    repairs.insert((mesh.index(), prim.index()), (js.clone(), ws.clone()));
                }
            }
            let packed = diagnostics.as_ref().map(|_| {
                ws.iter()
                    .map(|&w| {
                        crate::cook::anim::quantize_weights(w).map(|q| f32::from(q) / 65535.0)
                    })
                    .collect::<Vec<_>>()
            });
            for binding in bindings {
                let Binding {
                    roots,
                    region,
                    poses,
                    ..
                } = binding;
                let cross = js
                    .iter()
                    .zip(&ws)
                    .filter(|(js, ws)| {
                        let mut weights = vec![0.0; roots.len()];
                        for (&j, &w) in js.iter().zip(ws.iter()) {
                            if let Some(r) = region[j as usize] {
                                weights[r] += w;
                            }
                        }
                        // Sibling limbs normally share the pelvis or chest.
                        weights.iter().filter(|&&w| w > 0.02).count() >= 2
                    })
                    .count();
                let label = format!(
                    "skin {} mesh {} '{}' primitive {}",
                    binding.skin,
                    mesh.index(),
                    mesh.name().unwrap_or(""),
                    prim.index()
                );
                notes.push(format!("skin diagnostics: {label}: {} vertices, {cross} cross-limb vertices (information only), {} probe poses", positions.len(), poses.len()));
                for bend in &binding.bends {
                    if let Some(offset) = bend.mismatch(&positions, &js, &ws) {
                        notes.push(format!("warning: skin bind: {label}: {} lies {offset:.3} model units off the limb axis but the weighted mesh is nearly straight; check the bind pose and inverse bind matrices", bend.name));
                    }
                }
                for pose in poses {
                    let name = &pose.name;
                    let edges = stretched(&positions, &indices, &js, &ws, pose, FLOOR);
                    let bad: Vec<_> = edges.iter().map(|e| e.0).collect();
                    let most = most_stretched(&positions, &indices, &js, &ws, pose);
                    if let (Some(report), Some(packed)) = (diagnostics.as_deref_mut(), &packed) {
                        if let Some((triangle, bind, posed)) = most {
                            report.stretch.push(serde_json::json!({
                                "skin":binding.skin, "mesh":mesh.index(), "primitive":prim.index(),
                                "pose":name, "ratio":posed / bind, "triangle":triangle,
                                "bindEdge":bind, "posedEdge":posed
                            }));
                        }
                        let (vertex, error) = positions
                            .iter()
                            .enumerate()
                            .map(|(i, &p)| {
                                let before = pose.place(p, &js[i], &ws[i]);
                                let after = pose.place(p, &js[i], &packed[i]);
                                (i, before.distance(after))
                            })
                            .max_by(|a, b| a.1.total_cmp(&b.1))
                            .unwrap_or_default();
                        report.quantization.push(serde_json::json!({
                            "skin":binding.skin, "mesh":mesh.index(), "primitive":prim.index(),
                            "pose":name, "vertex":vertex, "maxPositionError":error
                        }));
                        report
                            .issues
                            .extend(edges.into_iter().map(|(triangle, bind, posed)| {
                                serde_json::json!({
                                    "stage":"import", "kind":"stretch", "skin":binding.skin,
                                    "mesh":mesh.index(), "primitive":prim.index(), "pose":name,
                                    "triangle":triangle, "bindEdge":bind, "posedEdge":posed,
                                    "threshold":stretch_threshold(bind, FLOOR)
                                })
                            }));
                    }
                    let severity = if bad.is_empty() {
                        "skin diagnostics:"
                    } else {
                        "warning: skin stretch:"
                    };
                    let hint = if bad.is_empty() {
                        ""
                    } else if src.skin_notes.iter().any(|n| n.starts_with("skin relax:")) {
                        "; stretch remains after relaxSkin; inspect the listed source triangles' joint weights"
                    } else {
                        "; set relaxSkin: true on the model to relax stretched regions"
                    };
                    let largest = most.map_or(String::new(), |(t, bind, posed)| {
                        format!("largest edge stretch {:.2}x ({bind:.4} to {posed:.4}) in triangle {t}; ", posed / bind)
                    });
                    notes.push(format!("{severity} {label}: {name}: {} stretched triangles (longest edge >2.5x bind and >0.08 model units); {largest}source triangle IDs {bad:?}{hint}", bad.len()));
                }
            }
        }
    }
    Ok((notes, repairs))
}

/// A posed edge shorter than this is no failure of weights made elsewhere.
const FLOOR: f32 = 0.08;

fn stretch_threshold(bind: f32, floor: f32) -> f32 {
    (2.5 * bind).max(floor)
}

/// The shortest posed edge that can be seen: half a hundredth of the mesh.
fn least_seen(positions: &[Vec3], pose: &Pose) -> f32 {
    let (lo, hi) = positions
        .iter()
        .map(|&p| pose.bind.transform_point3(p))
        .fold((Vec3::INFINITY, Vec3::NEG_INFINITY), |(lo, hi), p| {
            (lo.min(p), hi.max(p))
        });
    0.005 * lo.distance(hi)
}

/// The side of a triangle a pose stretches most over its bind length: its
/// triangle, that length and the posed one. Sides too short to be seen
/// even posed do not count.
fn most_stretched(
    positions: &[Vec3],
    indices: &[u32],
    js: &[[u16; 4]],
    ws: &[[f32; 4]],
    pose: &Pose,
) -> Option<(usize, f32, f32)> {
    let bind: Vec<_> = positions
        .iter()
        .map(|&p| pose.bind.transform_point3(p))
        .collect();
    let seen = least_seen(positions, pose);
    let posed: Vec<Vec3> = positions
        .iter()
        .zip(js)
        .zip(ws)
        .map(|((&p, js), ws)| pose.place(p, js, ws))
        .collect();
    let mut most: Option<(usize, f32, f32)> = None;
    for (id, t) in indices.as_chunks::<3>().0.iter().enumerate() {
        for (a, b) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
            let (a, b) = (a as usize, b as usize);
            let (rest, now) = (bind[a].distance(bind[b]), posed[a].distance(posed[b]));
            if now > seen && rest > 0.0 && most.is_none_or(|m| now * m.1 > m.2 * rest) {
                most = Some((id, rest, now));
            }
        }
    }
    most
}

fn stretched(
    positions: &[Vec3],
    indices: &[u32],
    js: &[[u16; 4]],
    ws: &[[f32; 4]],
    pose: &Pose,
    floor: f32,
) -> Vec<(usize, f32, f32)> {
    let bind: Vec<_> = positions
        .iter()
        .map(|&p| pose.bind.transform_point3(p))
        .collect();
    let posed: Vec<Vec3> = positions
        .iter()
        .zip(js)
        .zip(ws)
        .map(|((&p, js), ws)| pose.place(p, js, ws))
        .collect();
    indices
        .as_chunks::<3>()
        .0
        .iter()
        .enumerate()
        .filter_map(|(id, t)| {
            let e0 = longest(&bind, t);
            let e1 = longest(&posed, t);
            (e1 > stretch_threshold(e0, floor)).then_some((id, e0, e1))
        })
        .collect()
}
