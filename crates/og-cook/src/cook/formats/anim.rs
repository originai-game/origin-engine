//! glTF skins, animations and morph targets → the `<model>#anim` blob
//! (`og.Animation`, `format.rs`): the node hierarchy in the model blob's
//! order, skins with their inverse bind matrices, clips resampled at a
//! fixed rate, the skinned primitives' joints and weights per cooked vertex
//! and the morph targets' deltas per cooked vertex.
//!
//! Resampling evaluates the glTF sampler in f64 exactly as the
//! specification defines it (STEP; LINEAR, with shortest-arc slerp for
//! rotations; CUBICSPLINE Hermite, rotations normalised), at `i / rate` for
//! `i` in `0..frames` and at the clip's end; a key within a microsecond of
//! a sample time counts as reached. `rate` is the import settings'
//! `animation { rate }`, else the source's own key rate rounded (1 / its
//! smallest key interval), clamped to 1..=120 Hz; the source rate is kept.
//!
//! Visibility: the nodes a glTF hides at rest (`KHR_node_visibility`) are
//! the blob's `hidden` table, and an animation's visibility tracks (the
//! engine's [`VISIBILITY_EXTENSION`]) are STEP channels of 0 or 1 on
//! `path::VISIBILITY`, resampled like any STEP channel.

use super::model::{self, GltfSource, Strings};
use super::{
    CookError, Cx, Exec, Job, KindDef, MeshOptions, Out, PlanState, Planned, Source, stamp,
};
use crate::format::{self, *};
use og_blob::BlobWriter;
use std::path::Path;

mod authored;
mod constraints;
mod moves;
pub(crate) mod pose_shapes;
pub use authored::AuthoredClip;
pub use moves::authored_grip;
pub(crate) use moves::{Move, PreparedMove};

/// Per-vertex deltas of one morph target.
type Deltas = Vec<[f32; 3]>;

/// Captured before model preparation: retargeting and weight relaxation need
/// the same checked map that the rig writer will pack later.
pub(crate) struct PreparedRig {
    pub(crate) asset: og_anim::RigAsset,
    pub(crate) hash: u64,
    pub(crate) diagnostic: String,
}

/// What models' animation settings name besides models, by content ID.
#[derive(Default)]
pub(crate) struct Rigs {
    pub(crate) maps: std::collections::BTreeMap<String, PreparedRig>,
    pub(crate) moves: std::collections::BTreeMap<String, PreparedMove>,
}

pub(crate) struct Library {
    pub bytes: Vec<u8>,
    pub files: Vec<(String, Vec<u8>)>,
    pub settings: AnimSettings,
    pub hash: u64,
}

fn library(
    _root: &Path,
    id: &str,
    captured: Option<&std::collections::BTreeMap<String, Library>>,
) -> Result<(GltfSource, Vec<u8>, AnimSettings), String> {
    let lib = captured
        .and_then(|libraries| libraries.get(id))
        .ok_or_else(|| format!("{id}: library was not captured"))?;
    let model = model::load_with(&lib.bytes, &|file| {
        lib.files
            .iter()
            .find(|(name, _)| name == file)
            .map(|(_, bytes)| bytes.clone())
            .ok_or_else(|| format!("{file}: not a captured library input"))
    })?;
    Ok((model, lib.bytes.clone(), lib.settings.clone()))
}

/// Validates a rig and stores its native humanoid map, not author text.
fn cook_rig(rig: &og_anim::RigAsset, stamp: u64) -> Result<(Vec<u8>, Vec<String>), CookError> {
    rig.validate().map_err(|e| CookError(e.to_string()))?;
    let mut strings = Strings(Vec::new());
    let (scheme_offset, scheme_len) = strings.add(rig.scheme.as_deref().unwrap_or(""));
    let bones: Vec<_> = rig
        .bones
        .iter()
        .map(|(bone, node, _)| {
            let (node_offset, node_len) = strings.add(node.as_deref().unwrap_or(""));
            format::RigBoneRow {
                bone: *bone as u32,
                mapped: u32::from(node.is_some()),
                node_offset,
                node_len,
            }
        })
        .collect();
    let mut w = BlobWriter::new(format::Rig::type_hash(), stamp);
    w.table(
        "meta",
        &[format::RigMeta {
            scheme_offset,
            scheme_len,
            foot_height: u32::from(rig.foot_height.is_some()),
            left_height: rig.foot_height.unwrap_or_default()[0],
            right_height: rig.foot_height.unwrap_or_default()[1],
        }],
        format::row_hash::<format::RigMeta>(),
    )
    .table("bones", &bones, format::row_hash::<format::RigBoneRow>())
    .raw("strings", strings.0, 1);
    Ok((
        w.finish(),
        vec![format!(
            "rig: scheme {}, {} bone(s) named",
            rig.scheme.as_deref().unwrap_or("auto"),
            rig.bones.len()
        )],
    ))
}

/// Domain construction after the shared TS schema and before graph binding.
pub(crate) fn motion_action(
    input: crate::cook::source_schemas::media::clips::MotionAction,
) -> Result<og_bundle::motion_action::MotionAction, String> {
    use crate::cook::source_schemas::media::clips::Hand;
    let action = og_bundle::motion_action::MotionAction {
        source: input.source.id,
        clip: input.clip,
        rig: input.rig.map_or_else(String::new, |r| r.id),
        hold_start: input.hold_start,
        hold_end: input.hold_end,
        hand: match input.hand {
            None => "",
            Some(Hand::Left) => "left",
            Some(Hand::Right) => "right",
        }
        .into(),
        hand_target: input.hand_target.unwrap_or([0.0; 3]),
    };
    action.validate()?;
    Ok(action)
}

/// The blob carries native fields, never an embedded author document.
fn cook_motion_action(
    action: &og_bundle::motion_action::MotionAction,
    stamp: u64,
) -> (Vec<u8>, Vec<String>) {
    let mut strings = Strings(Vec::new());
    let (source_offset, source_len) = strings.add(&action.source);
    let (clip_offset, clip_len) = strings.add(&action.clip);
    let (rig_offset, rig_len) = strings.add(&action.rig);
    let mut w = BlobWriter::new(format::MotionAction::type_hash(), stamp);
    w.table(
        "meta",
        &[format::MotionActionMeta {
            source_offset,
            source_len,
            clip_offset,
            clip_len,
            rig_offset,
            rig_len,
            hold_start: action.hold_start,
            hold_end: action.hold_end,
            hand: match action.hand.as_str() {
                "left" => 1,
                "right" => 2,
                _ => 0,
            },
            target_x: action.hand_target[0],
            target_y: action.hand_target[1],
            target_z: action.hand_target[2],
        }],
        format::row_hash::<format::MotionActionMeta>(),
    )
    .raw("strings", strings.0, 1);
    (
        w.finish(),
        vec![format!(
            "motion-action: {} in {}",
            action.clip, action.source
        )],
    )
}

/// `animation { … }` import settings of a glTF.
#[derive(Clone, Debug, PartialEq)]
pub struct AnimSettings {
    /// Resampling rate for every clip (Hz); the source's own rate when absent.
    pub rate: Option<f32>,
    /// Extra markers: (clip name, marker name, seconds).
    pub events: Vec<(String, String, f32)>,
    /// Canonical content ID of this model's humanoid map; detected from the
    /// node names when absent.
    pub rig: Option<String>,
    /// Animation library glTFs (paths under `assets/`) whose clips are
    /// retargeted onto this model's skeleton and written into its `#anim`
    /// after its own clips (a clip of its own wins over a library's of the
    /// same name).
    pub libraries: Vec<String>,
    /// Retargeting solves the legs so planted feet stay on the ground.
    pub foot_ik: bool,
    pub foot_ik_by_clip: std::collections::BTreeMap<String, bool>,
    /// Clips written again mirrored (`og_anim::mirror`), after the
    /// library's: (the clip, the mirrored clip's name).
    pub mirrors: Vec<(String, String)>,
    /// Explicit local keys, resampled alongside the model's own glTF clips.
    pub clips: Vec<AuthoredClip>,
    /// `file.move` content IDs, each solved on this model's skeleton and
    /// written after the libraries' clips, before the mirrors.
    pub moves: Vec<String>,
    /// Quantised keys with keyframe reduction (`crate::anim_codec`)
    /// instead of f32 samples.
    pub compress: bool,
    /// The largest difference compression may make to a resampled value,
    /// per lane in the channel's units (metres, unit-quaternion
    /// components, scale factors, morph weights).
    pub tolerance: f32,
}

/// `animation { tolerance }` when the settings give none: 1e-4 (0.1 mm in
/// metres; 0.011° of rotation).
pub const DEFAULT_TOLERANCE: f32 = 1e-4;

impl Default for AnimSettings {
    fn default() -> Self {
        AnimSettings {
            rate: None,
            events: Vec::new(),
            rig: None,
            libraries: Vec::new(),
            foot_ik: true,
            foot_ik_by_clip: Default::default(),
            mirrors: Vec::new(),
            clips: Vec::new(),
            moves: Vec::new(),
            compress: false,
            tolerance: DEFAULT_TOLERANCE,
        }
    }
}

impl AnimSettings {
    pub(crate) fn from_input(
        d: Option<&crate::cook::source_schemas::world::import::animation::Animation>,
    ) -> Result<Self, String> {
        let mut a = Self::default();
        let Some(d) = d else { return Ok(a) };
        a.rate = d.rate;
        a.compress = d.compress.unwrap_or(a.compress);
        a.tolerance = d.tolerance.unwrap_or(a.tolerance);
        a.foot_ik = d.foot_ik.unwrap_or(a.foot_ik);
        a.foot_ik_by_clip.clone_from(&d.foot_ik_by_clip);
        a.rig = d.rig.as_ref().map(|r| r.id.clone());
        a.libraries = d.libraries.iter().map(|r| r.id.clone()).collect();
        a.moves = d.moves.iter().map(|r| r.id.clone()).collect();
        if a.libraries.is_empty() && !a.foot_ik_by_clip.is_empty() {
            return Err("footIkByClip requires animation libraries".into());
        }
        a.events = d
            .events
            .iter()
            .map(|e| (e.clip.clone(), e.marker.clone(), e.time))
            .collect();
        for m in &d.mirrors {
            let name = m
                .name
                .clone()
                .unwrap_or_else(|| format!("{}.mirrored", m.clip));
            if name == m.clip || a.mirrors.iter().any(|(_, n)| n == &name) {
                return Err(format!("the mirrored clip '{name}' is named twice"));
            }
            a.mirrors.push((m.clip.clone(), name));
        }
        for c in &d.clips {
            if a.clips.iter().any(|clip| clip.name == c.name) {
                return Err(format!("duplicate clip '{}'", c.name));
            }
            a.clips.push(AuthoredClip::from_input(c)?);
        }
        Ok(a)
    }

    /// Whether clips come from beyond the model's own file and keys.
    pub(crate) fn adds_clips(&self) -> bool {
        !(self.libraries.is_empty() && self.mirrors.is_empty() && self.moves.is_empty())
    }

    pub fn describe(&self) -> String {
        let mut s = format!(
            "rate {} resample f64 skin u16x4/unorm16x4 morph f32 sparse codec meshopt-v1 samples {}",
            self.rate.map_or("source".to_string(), |r| r.to_string()),
            if self.compress {
                format!("quantized tolerance {}", self.tolerance)
            } else {
                "f32".to_string()
            }
        );
        for (c, n, t) in &self.events {
            s.push_str(&format!(" event {c:?} {n:?} {t}"));
        }
        if let Some(r) = &self.rig {
            s.push_str(&format!(" rig {r:?}"));
        }
        for l in &self.libraries {
            s.push_str(&format!(" library {l:?} retarget footIk {}", self.foot_ik));
        }
        for (clip, enabled) in &self.foot_ik_by_clip {
            s.push_str(&format!(" footIkByClip {clip:?} {enabled}"));
        }
        for (c, n) in &self.mirrors {
            s.push_str(&format!(" mirror {c:?} {n:?} mirror"));
        }
        if !self.clips.is_empty() {
            s.push_str(&format!(" authored-keys {:?}", self.clips));
        }
        for m in &self.moves {
            s.push_str(&format!(" move {m:?}"));
        }
        s
    }
}

/// What a model's retargeting reads besides the model: its captured rig, each
/// library with its import settings and rig, as `path=hash` lines (a file
/// that is missing is `path=missing`), for the cook stamp.
pub(crate) fn dependencies(
    _root: &Path,
    settings: &AnimSettings,
    rigs: &Rigs,
    source: &Source,
) -> String {
    let mut maps: Vec<_> = settings.rig.iter().cloned().collect();
    let captured = source.settings.libraries.get();
    let mut deps = Vec::new();
    for l in &settings.libraries {
        if let Some(libraries) = captured {
            if let Some(lib) = libraries.get(l) {
                deps.push(format!("{l}={:016x}", lib.hash));
                maps.extend(lib.settings.rig.clone());
            }
            continue;
        }
        deps.push(format!("{l}=missing"));
    }
    deps.extend(maps.iter().map(|id| match rigs.maps.get(id) {
        Some(rig) => format!("{id}={:016x}", rig.hash),
        None => format!("{id}=missing"),
    }));
    deps.extend(settings.moves.iter().map(|id| match rigs.moves.get(id) {
        Some(m) => format!("{id}={:016x}", m.hash),
        None => format!("{id}=missing"),
    }));
    deps.join("\n")
}

fn prepared_move<'a>(rigs: &'a Rigs, id: &str) -> Result<&'a PreparedMove, String> {
    rigs.moves
        .get(id)
        .ok_or_else(|| format!("unknown move content ID '{id}'"))
}

/// Map a skeleton with a captured checked declaration, else detect its names.
pub(crate) fn humanoid(
    rigs: &Rigs,
    rig: Option<&str>,
    skeleton: &og_anim::SkeletonAsset,
) -> Result<og_anim::HumanoidMap, String> {
    match rig {
        None => og_anim::RigAsset::default()
            .map(skeleton)
            .map_err(|e| e.reason().to_string()),
        Some(r) => {
            let rig = rigs
                .maps
                .get(r)
                .ok_or_else(|| format!("unknown rig content ID '{r}'"))?;
            rig.asset
                .map(skeleton)
                .map_err(|e| format!("{}{}", rig.diagnostic, e.reason()))
        }
    }
}

pub(crate) fn human_bones(
    doc: &gltf::Document,
    indices: &[u32],
) -> Result<Vec<HumanBoneRow>, String> {
    let mut rows = Vec::new();
    let mut add = |name: &str, entry: &serde_json::Value| {
        let Some(bone) = og_anim::human_bone(name) else {
            return Ok(());
        };
        let node = entry["node"]
            .as_u64()
            .and_then(|i| indices.get(usize::try_from(i).ok()?))
            .copied()
            .ok_or_else(|| format!("humanoid.humanBones.{name}: invalid glTF node"))?;
        if rows
            .iter()
            .any(|r: &HumanBoneRow| r.node == node || r.bone == bone as u32)
        {
            return Err(format!(
                "humanoid.humanBones.{name}: duplicate role or node {node}; assign each joint once"
            ));
        }
        rows.push(HumanBoneRow {
            bone: bone as u32,
            node,
        });
        Ok(())
    };
    if let Some(v) = doc.extension_value("VRMC_vrm") {
        for (name, entry) in v["humanoid"]["humanBones"]
            .as_object()
            .ok_or("VRMC_vrm: expected humanoid.humanBones object")?
        {
            add(name, entry)?;
        }
    } else if let Some(v) = doc.extension_value("VRM") {
        for entry in v["humanoid"]["humanBones"]
            .as_array()
            .ok_or("VRM: expected humanoid.humanBones array")?
        {
            let name = entry["bone"]
                .as_str()
                .ok_or("VRM: missing humanBones bone")?;
            let role = name
                .replace("ThumbProximal", "ThumbMetacarpal")
                .replace("ThumbIntermediate", "ThumbProximal");
            add(&role, entry)?;
        }
    }
    Ok(rows)
}

/// Animation references can point outside the scenes, including at helpers
/// which are not skin joints themselves.
pub(super) fn mark_pose_nodes(doc: &gltf::Document, keep: &mut [bool]) -> Result<(), CookError> {
    for skin in doc.skins() {
        for n in skin.joints().chain(skin.skeleton()) {
            keep[n.index()] = true;
        }
    }
    for animation in doc.animations() {
        for ch in animation.channels() {
            keep[ch.target().node().index()] = true;
        }
        if let Some(ext) = animation.extension_value(VISIBILITY_EXTENSION) {
            for ch in ext["channels"].as_array().into_iter().flatten() {
                if let Some(i) = ch["node"].as_u64().and_then(|i| keep.get_mut(i as usize)) {
                    *i = true;
                }
            }
        }
    }
    let identity: Vec<_> = (0..keep.len() as u32).collect();
    for bone in human_bones(doc, &identity).map_err(CookError)? {
        keep[bone.node as usize] = true;
    }
    for node in doc.nodes() {
        if let Some(ext) = node.extension_value(constraints::EXTENSION) {
            let i = node.index();
            let driver = constraints::parse(ext, i as u32, &identity)
                .map_err(|why| CookError(format!("{} node {i}: {why}", constraints::EXTENSION)))?;
            keep[i] = true;
            keep[driver.source as usize] = true;
        }
    }
    Ok(())
}

/// Whether a glTF has anything for an animation blob.
pub fn wanted(src: &GltfSource) -> bool {
    src.doc.skins().next().is_some()
        || src.doc.extension_value("VRMC_vrm").is_some()
        || src.doc.extension_value("VRM").is_some()
        || src.doc.animations().next().is_some()
        || src
            .doc
            .nodes()
            .any(|n| n.extension_value(constraints::EXTENSION).is_some())
        || src
            .doc
            .meshes()
            .flat_map(|m| m.primitives())
            .any(|p| p.morph_targets().next().is_some())
}

/// The glTF JSON (for `extras`, which the gltf crate is built without).
/// The glTF's JSON as the model loader read it (`KHR_animation_pointer`
/// visibility channels rewritten as [`VISIBILITY_EXTENSION`] entries).
fn json(bytes: &[u8]) -> Option<serde_json::Value> {
    model::source_json(bytes)
}

/// The value of a sampler at `t`, `lanes` floats, per the glTF specification.
fn evaluate(
    interpolation: u32,
    times: &[f32],
    values: &[f32],
    lanes: usize,
    rotation: bool,
    t: f64,
) -> Vec<f64> {
    let cubic = interpolation == interpolation::CUBICSPLINE;
    let stride = if cubic { 3 * lanes } else { lanes };
    let value = |k: usize| -> Vec<f64> {
        let at = k * stride + if cubic { lanes } else { 0 };
        values[at..at + lanes].iter().map(|&v| v as f64).collect()
    };
    let n = times.len();
    let reached = |k: usize| (times[k] as f64) <= t + 1e-6;
    if n == 1 || !reached(0) {
        return finish(value(0), rotation);
    }
    if reached(n - 1) {
        return finish(value(n - 1), rotation);
    }
    let mut k = 0;
    while k + 1 < n && reached(k + 1) {
        k += 1;
    }
    let (t0, t1) = (times[k] as f64, times[k + 1] as f64);
    let dt = t1 - t0;
    let u = if dt > 0.0 {
        ((t - t0) / dt).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let (a, b) = (value(k), value(k + 1));
    let out = match interpolation {
        interpolation::STEP => a,
        interpolation::CUBICSPLINE => {
            let out_tangent = &values[k * stride + 2 * lanes..k * stride + 3 * lanes];
            let in_tangent = &values[(k + 1) * stride..(k + 1) * stride + lanes];
            let (u2, u3) = (u * u, u * u * u);
            (0..lanes)
                .map(|i| {
                    (2.0 * u3 - 3.0 * u2 + 1.0) * a[i]
                        + (u3 - 2.0 * u2 + u) * dt * out_tangent[i] as f64
                        + (-2.0 * u3 + 3.0 * u2) * b[i]
                        + (u3 - u2) * dt * in_tangent[i] as f64
                })
                .collect()
        }
        _ if rotation => slerp(&a, &b, u),
        _ => (0..lanes).map(|i| a[i] + (b[i] - a[i]) * u).collect(),
    };
    finish(out, rotation)
}

fn finish(mut v: Vec<f64>, rotation: bool) -> Vec<f64> {
    if rotation {
        let len = v.iter().map(|x| x * x).sum::<f64>().sqrt();
        if len > 0.0 {
            v.iter_mut().for_each(|x| *x /= len);
        }
    }
    v
}

fn slerp(a: &[f64], b: &[f64], u: f64) -> Vec<f64> {
    let mut d: f64 = (0..4).map(|i| a[i] * b[i]).sum();
    let mut b = b.to_vec();
    if d < 0.0 {
        d = -d;
        b.iter_mut().for_each(|x| *x = -*x);
    }
    if d > 0.999_999 {
        return (0..4).map(|i| a[i] + (b[i] - a[i]) * u).collect();
    }
    let theta = d.acos();
    let s = theta.sin();
    let (wa, wb) = (((1.0 - u) * theta).sin() / s, (u * theta).sin() / s);
    (0..4).map(|i| wa * a[i] + wb * b[i]).collect()
}

#[derive(Clone, Debug, PartialEq)]
struct SourceChannel {
    node: u32,
    path: u32,
    interpolation: u32,
    lanes: usize,
    times: Vec<f32>,
    values: Vec<f32>,
}

fn read_channels(
    src: &GltfSource,
    anim: &gltf::Animation,
    new_index: &[u32],
) -> Result<Vec<SourceChannel>, String> {
    let mut out = Vec::new();
    for (ci, ch) in anim.channels().enumerate() {
        let reader = ch.reader(|b| Some(&src.buffers[b.index()].0[..]));
        let times: Vec<f32> = reader
            .read_inputs()
            .ok_or_else(|| format!("channel {ci} has no input"))?
            .collect();
        use gltf::animation::util::ReadOutputs;
        let (path, lanes, values): (u32, usize, Vec<f32>) = match reader
            .read_outputs()
            .ok_or_else(|| format!("channel {ci} has no output"))?
        {
            ReadOutputs::Translations(v) => (path::TRANSLATION, 3, v.flatten().collect()),
            ReadOutputs::Rotations(v) => (path::ROTATION, 4, v.into_f32().flatten().collect()),
            ReadOutputs::Scales(v) => (path::SCALE, 3, v.flatten().collect()),
            ReadOutputs::MorphTargetWeights(v) => {
                let all: Vec<f32> = v.into_f32().collect();
                let per_key = if ch.sampler().interpolation()
                    == gltf::animation::Interpolation::CubicSpline
                {
                    3
                } else {
                    1
                };
                let lanes = all.len() / (times.len() * per_key).max(1);
                (path::WEIGHTS, lanes.max(1), all)
            }
        };
        let interpolation = match ch.sampler().interpolation() {
            gltf::animation::Interpolation::Linear => interpolation::LINEAR,
            gltf::animation::Interpolation::Step => interpolation::STEP,
            gltf::animation::Interpolation::CubicSpline => interpolation::CUBICSPLINE,
        };
        let per_key = if interpolation == interpolation::CUBICSPLINE {
            3
        } else {
            1
        };
        if times.is_empty() || values.len() != times.len() * per_key * lanes {
            return Err(format!(
                "channel {ci}: {} keys but {} output floats for {lanes} lanes",
                times.len(),
                values.len()
            ));
        }
        if times.windows(2).any(|w| w[1] < w[0]) || times.iter().any(|t| !t.is_finite()) {
            return Err(format!("channel {ci}: key times are not increasing"));
        }
        out.push(SourceChannel {
            node: new_index[ch.target().node().index()],
            path,
            interpolation,
            lanes,
            times,
            values,
        });
    }
    Ok(out)
}

pub(super) const STRESS_SAMPLES: usize = 17;

/// Bounded samples for explicit weight repair. Use the importer's sampler so
/// cubic rotations and stepped tracks match the clip that will be played.
pub(super) fn stress_frames(
    src: &GltfSource,
    new_index: &[u32],
    skeleton: &og_anim::SkeletonAsset,
) -> Result<Vec<Vec<og_core::glam::Mat4>>, String> {
    use og_core::glam::{Quat, Vec3};
    let mut frames = Vec::new();
    for anim in src.doc.animations() {
        let channels = read_channels(src, &anim, new_index)?;
        let end = channels
            .iter()
            .flat_map(|c| c.times.last())
            .copied()
            .fold(0., f32::max);
        if end == 0. {
            continue;
        }
        for i in 0..STRESS_SAMPLES {
            let mut pose = skeleton.rest_pose();
            for c in &channels {
                if c.path == path::WEIGHTS {
                    continue;
                }
                let v = evaluate(
                    c.interpolation,
                    &c.times,
                    &c.values,
                    c.lanes,
                    c.path == path::ROTATION,
                    f64::from(end) * i as f64 / (STRESS_SAMPLES - 1) as f64,
                );
                let node = &mut pose[c.node as usize];
                let xyz = Vec3::new(v[0] as f32, v[1] as f32, v[2] as f32);
                match c.path {
                    path::TRANSLATION => node.translation = xyz,
                    path::ROTATION => node.rotation = Quat::from_vec4(xyz.extend(v[3] as f32)),
                    path::SCALE => node.scale = xyz,
                    _ => unreachable!(),
                }
            }
            frames.push(skeleton.model_matrices(&pose));
        }
    }
    Ok(frames)
}

/// The engine's glTF extension for visibility tracks, on an animation:
/// `"extensions": { "OG_animation_visibility": { "channels": [{ "sampler":
/// <index into the animation's samplers>, "node": <node> }] } }`, each
/// sampler's output a float scalar per key (visible from 0.5, hidden
/// below), held from key to key whatever its interpolation says. (glTF's
/// own way, `KHR_animation_pointer` onto `KHR_node_visibility/visible`, is
/// a channel path the gltf crate refuses to load: the model loader rewrites
/// such a channel as an entry of this extension before it parses the file,
/// `model::pointer_visibility`.)
pub const VISIBILITY_EXTENSION: &str = "OG_animation_visibility";

/// The nodes a glTF hides at rest (`KHR_node_visibility` `visible: false`),
/// as cooked node indices, ascending.
fn hidden_at_rest(json: Option<&serde_json::Value>, new_index: &[u32]) -> Vec<u32> {
    let mut hidden: Vec<u32> = json
        .and_then(|j| j.get("nodes")?.as_array())
        .map(|nodes| {
            nodes
                .iter()
                .enumerate()
                .filter(|(_, n)| {
                    n.pointer("/extensions/KHR_node_visibility/visible")
                        .and_then(|v| v.as_bool())
                        == Some(false)
                })
                .filter_map(|(i, _)| new_index.get(i).copied())
                .filter(|&i| i != NONE)
                .collect()
        })
        .unwrap_or_default();
    hidden.sort_unstable();
    hidden
}

/// The visibility tracks of an animation ([`VISIBILITY_EXTENSION`]): one
/// STEP channel of 0 or 1 per entry.
fn read_visibility(
    src: &GltfSource,
    json: Option<&serde_json::Value>,
    anim: &gltf::Animation,
    new_index: &[u32],
) -> Result<Vec<SourceChannel>, String> {
    let Some(list) = json
        .and_then(|j| j.get("animations")?.get(anim.index()))
        .and_then(|a| a.pointer(&format!("/extensions/{VISIBILITY_EXTENSION}/channels")))
    else {
        return Ok(Vec::new());
    };
    let list = list
        .as_array()
        .ok_or_else(|| format!("{VISIBILITY_EXTENSION}: channels is not a list"))?;
    let mut out = Vec::with_capacity(list.len());
    for (ci, entry) in list.iter().enumerate() {
        let what = |r: &str| format!("{VISIBILITY_EXTENSION} channel {ci}: {r}");
        let index = |key: &str| {
            entry
                .get(key)
                .and_then(|v| v.as_u64())
                .map(|v| v as usize)
                .ok_or_else(|| what(&format!("needs a \"{key}\" index")))
        };
        let (sampler, node) = (index("sampler")?, index("node")?);
        let sampler = anim
            .samplers()
            .nth(sampler)
            .ok_or_else(|| what(&format!("sampler {sampler} is not the animation's")))?;
        let node = *new_index
            .get(node)
            .ok_or_else(|| what(&format!("node {node} is not the glTF's")))?;
        let floats = |a: gltf::Accessor| -> Result<Vec<f32>, String> {
            if a.data_type() != gltf::accessor::DataType::F32
                || a.dimensions() != gltf::accessor::Dimensions::Scalar
            {
                return Err(what("its sampler's input and output are float scalars"));
            }
            gltf::accessor::Iter::<f32>::new(a, |b| Some(&src.buffers[b.index()].0[..]))
                .map(|i| i.collect())
                .ok_or_else(|| what("its accessor has no data"))
        };
        let times = floats(sampler.input())?;
        // The output: floats, or KHR_animation_pointer's booleans, unsigned
        // bytes (0 hidden, any other value shown).
        let output = sampler.output();
        let mut values = if output.data_type() == gltf::accessor::DataType::U8
            && output.dimensions() == gltf::accessor::Dimensions::Scalar
        {
            gltf::accessor::Iter::<u8>::new(output, |b| Some(&src.buffers[b.index()].0[..]))
                .map(|i| i.map(|v| if v != 0 { 1.0 } else { 0.0 }).collect())
                .ok_or_else(|| what("its accessor has no data"))?
        } else {
            floats(output)?
        };
        // A CUBICSPLINE sampler's key is (in-tangent, value, out-tangent).
        if sampler.interpolation() == gltf::animation::Interpolation::CubicSpline
            && values.len() == times.len() * 3
        {
            values = values.chunks(3).map(|k| k[1]).collect();
        }
        if times.is_empty() || values.len() != times.len() {
            return Err(what(&format!(
                "{} keys but {} values",
                times.len(),
                values.len()
            )));
        }
        if times.windows(2).any(|w| w[1] < w[0]) || times.iter().any(|t| !t.is_finite()) {
            return Err(what("key times are not increasing"));
        }
        out.push(SourceChannel {
            node,
            path: path::VISIBILITY,
            interpolation: interpolation::STEP,
            lanes: 1,
            times,
            values: values
                .iter()
                .map(|&v| if v >= 0.5 { 1.0 } else { 0.0 })
                .collect(),
        });
    }
    Ok(out)
}

fn events_of(
    json: Option<&serde_json::Value>,
    anim_index: usize,
    clip: &str,
    settings: &AnimSettings,
    duration: f32,
) -> Result<Vec<(String, f32)>, String> {
    let mut events: Vec<(String, f32)> = Vec::new();
    if let Some(list) = json
        .and_then(|j| {
            j.get("animations")?
                .get(anim_index)?
                .get("extras")?
                .get("og.events")
        })
        .and_then(|e| e.as_array())
    {
        for e in list {
            let name = e.get("name").and_then(|n| n.as_str());
            let time = e.get("time").and_then(|t| t.as_f64());
            match (name, time) {
                (Some(n), Some(t)) => events.push((n.to_string(), t as f32)),
                _ => {
                    return Err(format!(
                        "clip '{clip}': an extras.\"og.events\" entry needs \"name\" and \"time\", got {e}"
                    ));
                }
            }
        }
    }
    for (c, n, t) in &settings.events {
        if c == clip {
            events.push((n.clone(), *t));
        }
    }
    for (n, t) in &events {
        if n.is_empty() || n.len() > 64 || n.contains('\0') {
            return Err(format!(
                "clip '{clip}': event '{n}' must be 1..=64 bytes of UTF-8"
            ));
        }
        if !(0.0..=duration).contains(t) {
            return Err(format!(
                "clip '{clip}': event '{n}' at {t} s is outside the clip (0..={duration} s)"
            ));
        }
    }
    events.sort_by(|a, b| a.1.total_cmp(&b.1).then_with(|| a.0.cmp(&b.0)));
    Ok(events)
}

/// The channels of a blob as they are written: rows, `samples` and
/// `packed`, each channel encoded by `crate::anim_codec`.
#[derive(Default)]
struct Samples {
    tolerance: Option<f32>,
    channels: Vec<ChannelRow>,
    samples: Vec<f32>,
    packed: Vec<u16>,
    /// Channels per codec, and the frames' floats before and the stored
    /// floats and u16s after.
    by_codec: [u32; 3],
    frames_in: usize,
}

impl Samples {
    fn push(
        &mut self,
        node: u32,
        path: u32,
        interpolation: u32,
        lanes: u32,
        frames: u32,
        data: &[f32],
    ) {
        let e = crate::anim_codec::encode(
            path,
            interpolation == interpolation::STEP,
            lanes,
            frames,
            data,
            self.tolerance,
        );
        self.by_codec[e.codec as usize] += 1;
        self.frames_in += data.len();
        self.channels.push(ChannelRow {
            node,
            path,
            interpolation,
            lanes,
            sample_offset: self.samples.len() as u32,
            codec: e.codec,
            keys: e.keys,
            packed_offset: self.packed.len() as u32,
        });
        self.samples.extend_from_slice(&e.floats);
        self.packed.extend_from_slice(&e.words);
    }

    fn describe(&self) -> String {
        format!(
            "samples: {} f32, {} constant, {} quantised channel(s); {} B of f32 samples stored in {} B{}",
            self.by_codec[0],
            self.by_codec[1],
            self.by_codec[2],
            self.frames_in * 4,
            self.samples.len() * 4 + self.packed.len() * 2,
            self.tolerance
                .map_or(String::new(), |t| format!(" (tolerance {t})"))
        )
    }
}

/// Quantises weights to unorm16 summing to exactly 65535 (the remainder on
/// the largest weight).
pub(in crate::cook) fn quantize_weights(w: [f32; 4]) -> [u16; 4] {
    let sum: f32 = w.iter().map(|x| x.max(0.0)).sum();
    if sum <= 0.0 {
        return [65535, 0, 0, 0];
    }
    let mut q = [0u16; 4];
    let mut total = 0u32;
    for i in 0..4 {
        q[i] = ((w[i].max(0.0) / sum) * 65535.0).round() as u16;
        total += q[i] as u32;
    }
    let big = (0..4)
        .max_by(|&a, &b| q[a].cmp(&q[b]).then(b.cmp(&a)))
        .unwrap_or(0);
    let fixed = q[big] as i64 + 65535 - total as i64;
    q[big] = fixed.clamp(0, 65535) as u16;
    q
}

fn clip_name(anim: &gltf::Animation<'_>) -> String {
    anim.name()
        .map_or_else(|| format!("clip{}", anim.index()), str::to_string)
}

/// Names available to file-bound graphs, including the existing library
/// and mirror processing. The animation cook validates and builds them.
pub(crate) fn clip_names(
    src: &GltfSource,
    settings: &AnimSettings,
    root: &Path,
    captured: Option<&std::collections::BTreeMap<String, Library>>,
    rigs: &Rigs,
) -> Result<Vec<String>, String> {
    let mut names: Vec<_> = src.doc.animations().map(|a| clip_name(&a)).collect();
    for c in &settings.clips {
        if names.contains(&c.name) {
            return Err(format!("clip '{}' already exists in the model", c.name));
        }
        names.push(c.name.clone());
    }
    for lib in &settings.libraries {
        let (model, _, lib_settings) = library(root, lib, captured)?;
        if !lib_settings.libraries.is_empty() {
            return Err(format!(
                "library '{lib}': an animation library cannot name libraries of its own"
            ));
        }
        // A library gives the clips of its own file, as its retargeting reads them.
        let own = AnimSettings {
            mirrors: Vec::new(),
            moves: Vec::new(),
            ..lib_settings
        };
        for name in clip_names(&model, &own, root, captured, rigs)? {
            if !names.contains(&name) {
                names.push(name);
            }
        }
    }
    for id in &settings.moves {
        let name = &prepared_move(rigs, id)?.decl.name;
        if names.contains(name) {
            return Err(format!("move '{id}': a clip is already called '{name}'"));
        }
        names.push(name.clone());
    }
    for (source, name) in &settings.mirrors {
        if !names.contains(source) {
            return Err(format!("mirror source clip '{source}' does not exist"));
        }
        if names.contains(name) {
            return Err(format!("mirrored clip '{name}' is already defined"));
        }
        names.push(name.clone());
    }
    Ok(names)
}

/// Cooks the animation blob of a captured glTF source. Libraries are read from
/// its asset root; humanoid maps come from checked snapshots. A library's clips are retargeted onto the
/// model's skeleton (`og_anim::retarget`, each rig's humanoid map from its
/// `rig` setting or detected) and written after the model's own clips; the
/// `mirror` clips (own or a library's) after those, mirrored on the
/// model's skeleton (`og_anim::mirror`), so nothing mirrors at run time.
/// `primitives` are the model cook's [`model::ModelNotes::sources`], which
/// the skin and morph streams are indexed by.
pub(crate) fn cook(
    source: &Source,
    mesh: &MeshOptions,
    settings: &AnimSettings,
    stamp: u64,
    rigs: &Rigs,
    primitives: &[model::PrimitiveSource],
) -> Result<(Vec<u8>, Vec<String>), CookError> {
    let src = source.gltf.as_ref().expect("imported model");
    let bytes = &source.bytes;
    if !settings.adds_clips() {
        return cook_with(src, bytes, mesh, settings, stamp, &[], Some(primitives));
    }
    let (extra, notes) = additional_clips(source, mesh, settings, rigs)?;
    let (blob, mut own_notes) =
        cook_with(src, bytes, mesh, settings, stamp, &extra, Some(primitives))?;
    own_notes.extend(notes);
    Ok((blob, own_notes))
}

/// A source's skeleton and clips as the cook resamples them, uncompressed
/// and without its libraries: what `og inspect model` measures.
pub(crate) fn resampled(
    src: &GltfSource,
    bytes: &[u8],
) -> Result<og_anim::cooked::CookedAnimation, CookError> {
    let (blob, _) = cook_with(
        src,
        bytes,
        &MeshOptions::default(),
        &AnimSettings::default(),
        0,
        &[],
        None,
    )?;
    og_anim::cooked::CookedAnimation::from_bytes("model#anim", &blob)
        .map_err(|e| CookError(e.to_string()))
}

pub(crate) fn additional_clips(
    source: &Source,
    mesh: &MeshOptions,
    settings: &AnimSettings,
    rigs: &Rigs,
) -> Result<(Vec<og_anim::ClipAsset>, Vec<String>), CookError> {
    let src = source.gltf.as_ref().expect("imported model");
    let bytes = &source.bytes;
    let root = &super::assets_root(source);
    // Retargeting reads the clips as resampled, never as compressed.
    let exact = AnimSettings {
        compress: false,
        ..settings.clone()
    };
    let (own_blob, _) = cook_with(src, bytes, mesh, &exact, 0, &[], None)?;
    let own = og_anim::cooked::CookedAnimation::from_bytes("model#anim", &own_blob)
        .map_err(|e| CookError(e.to_string()))?;
    let mut extra: Vec<og_anim::ClipAsset> = Vec::new();
    let mut solved = std::collections::BTreeSet::new();
    let mut notes = Vec::new();
    let target_map = if settings.libraries.is_empty() && settings.moves.is_empty() {
        None
    } else {
        Some(humanoid(rigs, settings.rig.as_deref(), &own.skeleton).map_err(CookError)?)
    };
    for lib in &settings.libraries {
        let target_map = target_map.as_ref().expect("a library has a target map");
        let fail = |e: String| CookError(format!("library '{lib}': {e}"));
        let (lib_src, lib_bytes, lib_settings) =
            library(root, lib, source.settings.libraries.get()).map_err(fail)?;
        if !lib_settings.libraries.is_empty() {
            return Err(fail(
                "an animation library cannot name libraries of its own".into(),
            ));
        }
        let lib_exact = AnimSettings {
            compress: false,
            ..lib_settings.clone()
        };
        let (lib_blob, _) = cook_with(&lib_src, &lib_bytes, mesh, &lib_exact, 0, &[], None)?;
        let library = og_anim::cooked::CookedAnimation::from_bytes("library#anim", &lib_blob)
            .map_err(|e| fail(e.to_string()))?;
        let source_map =
            humanoid(rigs, lib_settings.rig.as_deref(), &library.skeleton).map_err(fail)?;
        for c in &library.clips {
            if own.clip(&c.name).is_some() || extra.iter().any(|x| x.name == c.name) {
                notes.push(format!(
                    "library '{lib}': clip '{}' skipped, the model already has a clip of that name",
                    c.name
                ));
                continue;
            }
            let r = og_anim::retarget(
                &library.skeleton,
                &source_map,
                &own.skeleton,
                target_map,
                c,
                &og_anim::RetargetOptions {
                    foot_ik: settings
                        .foot_ik_by_clip
                        .get(&c.name)
                        .copied()
                        .unwrap_or(settings.foot_ik),
                    ..Default::default()
                },
            )
            .map_err(|e| fail(format!("clip '{}': {}", c.name, e.reason())))?;
            notes.push(format!(
                "library '{lib}': clip '{}' retargeted ({} -> {} names, {} bones, {} legs solved, {} twist bones, travel x{:.3}{})",
                c.name, source_map.scheme, target_map.scheme, r.bones, r.legs, r.twists, r.scale,
                if r.turn == 0 { String::new() } else { format!(", turned {}° to face as the model does", r.turn) }
            ));
            if r.legs > 0 {
                solved.insert(r.clip.name.clone());
            }
            extra.push(r.clip);
        }
    }
    for clip in settings.foot_ik_by_clip.keys() {
        if !extra.iter().any(|c| c.name == *clip) {
            return Err(CookError(format!(
                "footIkByClip: '{clip}' is not a retargeted library clip"
            )));
        }
    }
    for id in &settings.moves {
        let map = target_map.as_ref().expect("a move has a target map");
        let m = prepared_move(rigs, id).map_err(CookError)?;
        let fail = |e: String| CookError(format!("{}move '{id}': {e}", m.diagnostic));
        let name = &m.decl.name;
        if own.clip(name).is_some() || extra.iter().any(|c| c.name == *name) {
            return Err(fail(format!("a clip is already called '{name}'")));
        }
        let (clip, missed) = m
            .decl
            .solve(&own.skeleton, map, &|stance| {
                own.clip(stance)
                    .or_else(|| extra.iter().find(|c| c.name == stance))
            })
            .map_err(fail)?;
        notes.push(if missed.is_empty() {
            format!(
                "move '{id}': clip '{name}' solved ({} ticks, every goal reached)",
                m.decl.ticks()
            )
        } else {
            format!(
                "warning: move '{id}': clip '{name}' is out of reach by {}; the pose under the solve does not bring the limb to its goal",
                missed.join(", ")
            )
        });
        extra.push(clip);
    }
    for (from, name) in &settings.mirrors {
        let fail = |e: String| CookError(format!("mirror '{from}': {e}"));
        let clip = own
            .clip(from)
            .or_else(|| extra.iter().find(|c| c.name == *from))
            .ok_or_else(|| fail("the model and its libraries have no clip of that name".into()))?;
        if own.clip(name).is_some() || extra.iter().any(|c| c.name == *name) {
            return Err(fail(format!("a clip is already called '{name}'")));
        }
        let mut m = if let Some(map) = target_map.as_ref().filter(|_| solved.contains(from)) {
            solved.insert(name.clone());
            og_anim::mirror_with_foot_ik(&own.skeleton, clip, map)
        } else {
            og_anim::mirror(&own.skeleton, clip)
        }
        .map_err(|e| fail(e.reason().to_string()))?;
        m.name = name.clone();
        notes.push(format!("clip '{from}' mirrored as '{name}'"));
        extra.push(m);
    }
    Ok((extra, notes))
}

/// The blob of a glTF with `extra` clips (already bound to its nodes)
/// after its own, with the skin and morph streams of `primitives` (the
/// model cook's, [`model::ModelNotes::sources`]); without
/// them, a blob only read for its skeleton and clips.
fn cook_with(
    src: &GltfSource,
    bytes: &[u8],
    mesh: &MeshOptions,
    settings: &AnimSettings,
    stamp: u64,
    extra: &[og_anim::ClipAsset],
    primitives: Option<&[model::PrimitiveSource]>,
) -> Result<(Vec<u8>, Vec<String>), CookError> {
    let doc = &src.doc;
    let json = json(bytes);
    let mut notes = Vec::new();
    let mut strings = Strings(Vec::new());
    let order = model::node_order(doc, &mut |s| strings.add(s))?;
    let new_index = &order.new_index;
    let bones = human_bones(doc, new_index).map_err(CookError)?;
    let constraints = constraints::read(doc, &order)?;
    let shapes = pose_shapes::read(doc, new_index)?;
    if !constraints.is_empty() {
        notes.push(format!(
            "{} VRMC_node_constraint drivers",
            constraints.len()
        ));
    }

    // Skins.
    let mut skins = Vec::new();
    let mut joints: Vec<u32> = Vec::new();
    let mut inverse_binds: Vec<f32> = Vec::new();
    for skin in doc.skins() {
        let reader = skin.reader(|b| Some(&src.buffers[b.index()].0[..]));
        let ibms: Vec<[[f32; 4]; 4]> = reader
            .read_inverse_bind_matrices()
            .map(|m| m.collect())
            .unwrap_or_default();
        let first = joints.len() as u32;
        for (i, j) in skin.joints().enumerate() {
            joints.push(new_index[j.index()]);
            let m = ibms.get(i).copied().unwrap_or([
                [1.0, 0.0, 0.0, 0.0],
                [0.0, 1.0, 0.0, 0.0],
                [0.0, 0.0, 1.0, 0.0],
                [0.0, 0.0, 0.0, 1.0],
            ]);
            inverse_binds.extend(m.iter().flatten());
        }
        if !ibms.is_empty() && ibms.len() != skin.joints().count() {
            return Err(CookError(format!(
                "skin {}: {} inverse bind matrices for {} joints",
                skin.index(),
                ibms.len(),
                skin.joints().count()
            )));
        }
        let (name_offset, name_len) = strings.add(skin.name().unwrap_or(""));
        skins.push(SkinRow {
            joint_first: first,
            joint_count: joints.len() as u32 - first,
            skeleton: skin.skeleton().map_or(NONE, |n| new_index[n.index()]),
            name_offset,
            name_len,
        });
    }

    // Clips.
    let mut clips = Vec::new();
    let mut store = Samples {
        tolerance: settings.compress.then_some(settings.tolerance),
        ..Samples::default()
    };
    let mut events: Vec<EventRow> = Vec::new();
    let mut clip_names: Vec<String> = Vec::new();
    let mut inputs = Vec::new();
    for anim in doc.animations() {
        let name = clip_name(&anim);
        let mut source = read_channels(src, &anim, new_index)
            .map_err(|e| CookError(format!("animation '{name}': {e}")))?;
        source.extend(read_visibility(src, json.as_ref(), &anim, new_index).map_err(CookError)?);
        inputs.push((name, source, Some(anim.index())));
    }
    for clip in &settings.clips {
        inputs.push((
            clip.name.clone(),
            clip.bind(src, new_index).map_err(CookError)?,
            None,
        ));
    }
    for (name, source, source_index) in inputs {
        if clip_names.contains(&name) {
            return Err(CookError(format!(
                "two animations are called '{name}'; clips are found by name"
            )));
        }
        clip_names.push(name.clone());
        let duration = source
            .iter()
            .flat_map(|c| c.times.last())
            .fold(0.0f32, |a, &b| a.max(b));
        let min_step = source
            .iter()
            .flat_map(|c| c.times.windows(2).map(|w| (w[1] - w[0]) as f64))
            .filter(|&d| d > 1e-6)
            .fold(f64::MAX, f64::min);
        let source_rate = if min_step < f64::MAX {
            (1.0 / min_step) as f32
        } else {
            0.0
        };
        let rate = settings.rate.unwrap_or(if source_rate > 0.0 {
            source_rate.round()
        } else {
            30.0
        });
        let rate = rate.clamp(1.0, 120.0);
        // The art contract's motion (`conform::mesh`):
        // sampled at its step rate and held from pose to pose.
        let (rate, step) = match mesh.conform.as_ref().and_then(|c| c.motion.as_ref()) {
            Some(m) => {
                let (r, step, n) = m.clip(rate, duration, &name);
                notes.extend(n);
                (r, step)
            }
            None => (rate, false),
        };
        let frames = og_anim::ClipAsset::frames_for(duration, rate);
        let channel_first = store.channels.len() as u32;
        for c in &source {
            let mut data = Vec::with_capacity(frames as usize * c.lanes);
            for i in 0..frames {
                let t = (i as f64 / rate as f64).min(duration as f64);
                let v = evaluate(
                    c.interpolation,
                    &c.times,
                    &c.values,
                    c.lanes,
                    c.path == path::ROTATION,
                    t,
                );
                data.extend(v.iter().map(|&x| x as f32));
            }
            store.push(
                c.node,
                c.path,
                if step {
                    interpolation::STEP
                } else {
                    c.interpolation
                },
                c.lanes as u32,
                frames,
                &data,
            );
        }
        let event_first = events.len() as u32;
        for (n, t) in events_of(
            json.as_ref(),
            source_index.unwrap_or(usize::MAX),
            &name,
            settings,
            duration,
        )
        .map_err(CookError)?
        {
            let (name_offset, name_len) = strings.add(&n);
            events.push(EventRow {
                clip: clips.len() as u32,
                time: t,
                name_offset,
                name_len,
            });
        }
        let (name_offset, name_len) = strings.add(&name);
        clips.push(ClipRow {
            name_offset,
            name_len,
            duration,
            rate,
            source_rate,
            frames,
            channel_first,
            channel_count: store.channels.len() as u32 - channel_first,
            event_first,
            event_count: events.len() as u32 - event_first,
        });
        notes.push(format!(
            "clip '{name}': {:.3} s, {} channels, source {:.2} Hz resampled at {rate} Hz ({frames} frames), {} event(s)",
            duration,
            source.len(),
            source_rate,
            events.len() as u32 - event_first
        ));
    }
    for clip in extra {
        let channel_first = store.channels.len() as u32;
        for ch in &clip.channels {
            let interpolation = if ch.step {
                interpolation::STEP
            } else {
                interpolation::LINEAR
            };
            store.push(
                ch.node,
                ch.path.code(),
                interpolation,
                ch.lanes,
                clip.frames,
                &ch.decoded(clip.frames),
            );
        }
        let event_first = events.len() as u32;
        for e in &clip.events {
            let (name_offset, name_len) = strings.add(&e.name);
            events.push(EventRow {
                clip: clips.len() as u32,
                time: e.time,
                name_offset,
                name_len,
            });
        }
        let (name_offset, name_len) = strings.add(&clip.name);
        clips.push(ClipRow {
            name_offset,
            name_len,
            duration: clip.duration,
            rate: clip.rate,
            source_rate: clip.source_rate,
            frames: clip.frames,
            channel_first,
            channel_count: store.channels.len() as u32 - channel_first,
            event_first,
            event_count: events.len() as u32 - event_first,
        });
    }
    for (c, n, _) in &settings.events {
        if !clip_names.contains(c) {
            return Err(CookError(format!(
                "import settings: event '{n}' names clip '{c}', which the glTF does not have ({})",
                clip_names.join(", ")
            )));
        }
    }

    // Per-vertex data of the cooked primitives, indexed as the model blob
    // indexes them: `primitives` are the model cook's own, in its order.
    let mut skin_streams = Vec::new();
    let mut skin_data: Vec<u8> = Vec::new();
    let mut morphs = Vec::new();
    let mut targets = Vec::new();
    let mut morph_data: Vec<u8> = Vec::new();
    // The meshes already told that og.Blendshapes does not reach their last targets.
    let mut over_weighted = std::collections::BTreeSet::new();
    for (index, source) in primitives.unwrap_or_default().iter().enumerate() {
        let index = index as u32;
        let pi = source.primitive;
        let sources = &source.vertices;
        let m = doc
            .meshes()
            .nth(source.meshes[0])
            .expect("the model cook's mesh");
        let target_names: Vec<String> = json
            .as_ref()
            .and_then(|j| {
                j.get("meshes")?
                    .get(m.index())?
                    .get("extras")?
                    .get("targetNames")
            })
            .and_then(|t| t.as_array())
            .map(|a| {
                a.iter()
                    .map(|n| n.as_str().unwrap_or("").to_string())
                    .collect()
            })
            .unwrap_or_default();
        let default_weights: Vec<f32> = m.weights().map(|w| w.to_vec()).unwrap_or_default();
        let what = format!("mesh '{}' primitive {pi}", m.name().unwrap_or(""));
        let vertex_count = sources.len();
        // cook_primitive concatenates MSFT_lod vertices before welding. Use
        // exactly that address space for every deformation attribute too.
        let mut skin = Vec::new();
        let mut morph: Vec<(Deltas, Option<Deltas>)> = Vec::new();
        let mut span = 0f32;
        let mut base = 0;
        for (level, &mi) in source.meshes.iter().enumerate() {
            let prim = doc
                .meshes()
                .nth(mi)
                .and_then(|m| m.primitives().nth(pi))
                .expect("the model cook's primitive");
            let reader = prim.reader(|b| Some(&src.buffers[b.index()].0[..]));
            let Some(positions) = reader.read_positions() else {
                continue;
            };
            let count = positions.len();
            let pair = reader.read_joints(0).zip(reader.read_weights(0));
            if level > 0 && pair.is_some() == skin.is_empty() {
                return Err(CookError(format!(
                    "{what}: MSFT_lod level {level} must match the full mesh's skin attributes"
                )));
            }
            if let Some((j, w)) = pair {
                let (j, w) = (j.into_u16(), w.into_f32());
                if j.len() != count || w.len() != count {
                    return Err(CookError(format!(
                        "{what}: level {level} skin attributes must match {count} positions"
                    )));
                }
                skin.extend(j.zip(w));
            }
            if level == 0 {
                morph.resize_with(prim.morph_targets().count(), Default::default);
                if !morph.is_empty() {
                    use og_core::glam::Vec3;
                    let (lo, hi) = positions
                        .map(Vec3::from)
                        .fold((Vec3::INFINITY, Vec3::NEG_INFINITY), |(lo, hi), p| {
                            (lo.min(p), hi.max(p))
                        });
                    span = (hi - lo).max_element();
                }
            } else if prim.morph_targets().count() != morph.len() {
                notes.push(format!("{what}: MSFT_lod level {level} has {} morph targets, expected {}; missing deltas are zero, extra targets ignored",prim.morph_targets().count(),morph.len()));
            }
            for ((p, n), (dp, dn, _)) in morph.iter_mut().zip(reader.read_morph_targets()) {
                if let Some(dp) = dp {
                    p.resize(base, [0.; 3]);
                    p.extend(dp);
                }
                if let Some(dn) = dn {
                    let n = n.get_or_insert_with(Vec::new);
                    n.resize(base, [0.; 3]);
                    n.extend(dn);
                }
            }
            base += count;
        }
        if !skin.is_empty() {
            let mut packed = Vec::with_capacity(vertex_count * 16);
            for &s in sources {
                let (jj, ww) = skin[s as usize];
                let q = quantize_weights(ww);
                for v in jj {
                    packed.extend_from_slice(&v.to_le_bytes());
                }
                for v in q {
                    packed.extend_from_slice(&v.to_le_bytes());
                }
            }
            let enc = model::encode_vertices(&packed, vertex_count, 16)
                .map_err(|e| CookError(format!("{what}: {e}")))?;
            while !skin_data.len().is_multiple_of(4) {
                skin_data.push(0);
            }
            skin_streams.push(SkinStreamRow {
                primitive: index,
                mesh: m.index() as u32,
                vertex_count: vertex_count as u32,
                data_offset: skin_data.len() as u32,
                data_size: enc.len() as u32,
            });
            skin_data.extend_from_slice(&enc);
        }
        let weighed = og_anim::BLENDSHAPES;
        if morph.len() > weighed && over_weighted.insert(m.index()) {
            let named = target_names
                .get(weighed..)
                .map(|n| n.join(", "))
                .filter(|n| !n.is_empty())
                .map_or(String::new(), |n| format!(" ({n})"));
            notes.push(format!(
                "warning: morph targets: {what}: {} morph targets; og.Blendshapes weighs the first {weighed}, so targets {weighed} to {}{named} never move. Keep at most {weighed} on a mesh: merge or drop the rest, or split the mesh",
                morph.len(),
                morph.len() - 1
            ));
        }
        if !morph.is_empty() {
            use og_core::glam::Vec3;
            let normals = morph.iter().any(|t| t.1.is_some());
            let stride = if normals { 12 } else { 8 };
            // One target may lose 1/16 px across a 4096 px primitive, at
            // most 2.5 µm in glTF metres. For a mix with sum |weights| <= 4
            // this bounds dropped motion by 1/4 px and the change in a unit
            // light's normal dot by half an 8-bit level. Both bounds scale
            // linearly with the weights; neither depends on target order.
            let position_limit = (span / 65536.).min(2.5e-6);
            let normal_limit = 0.125 / 255.;
            // Split vertices (including generated LODs) share their source's
            // complete set of deltas. Keep the first cooked index as owner.
            let mut owner = vec![u32::MAX; base];
            let mut unique = Vec::new();
            let mut copies = Vec::new();
            for (v, &s) in sources.iter().enumerate() {
                let first = &mut owner[s as usize];
                if *first == u32::MAX {
                    *first = v as u32;
                    unique.push((v as u32, s as usize));
                } else {
                    copies.push([v as u32, *first]);
                }
            }
            let mut packed = Vec::new();
            let mut indices: Vec<u8> = Vec::new();
            let mut moved = 0u32;
            let target_first = targets.len() as u32;
            for (t, (p, n)) in morph.iter().enumerate() {
                let first = moved;
                let n = n.as_deref().unwrap_or_default();
                // Span the target exactly. Use only as many codes as its
                // error budget needs, up to the full signed 16-bit range.
                let step = |values: &[[f32; 3]], limit: f32| {
                    let peak = values.iter().flatten().fold(0f32, |a, x| a.max(x.abs()));
                    if peak == 0. {
                        return 1.;
                    }
                    peak / (peak / limit).ceil().min(i16::MAX as f32)
                };
                let position_step = step(p, position_limit);
                let normal_step = step(n, normal_limit);
                for &(v, s) in &unique {
                    let dp = Vec3::from(p.get(s).copied().unwrap_or_default());
                    let dn = Vec3::from(n.get(s).copied().unwrap_or_default());
                    if dp.length() <= position_limit && dn.length() <= normal_limit {
                        continue;
                    }
                    let mut write = |delta: Vec3, step: f32| {
                        for x in delta.to_array() {
                            let q = (x / step).round() as i16;
                            packed.extend_from_slice(&q.to_le_bytes());
                        }
                    };
                    write(dp, position_step);
                    if normals {
                        write(dn, normal_step);
                    } else {
                        packed.extend_from_slice(&[0; 2]);
                    }
                    indices.extend_from_slice(&v.to_le_bytes());
                    moved += 1;
                }
                let (name_offset, name_len) =
                    strings.add(target_names.get(t).map_or("", |s| s.as_str()));
                targets.push(TargetRow {
                    name_offset,
                    name_len,
                    default_weight: default_weights.get(t).copied().unwrap_or(0.0),
                    moved_first: first,
                    moved_count: moved - first,
                    position_step,
                    normal_step,
                });
            }
            if moved == 0 {
                copies.clear();
            }
            for &v in copies.iter().flatten() {
                indices.extend_from_slice(&v.to_le_bytes());
            }
            let mut put = |bytes: &[u8], stride: usize| -> Result<(u32, u32), CookError> {
                if bytes.is_empty() {
                    return Ok((morph_data.len() as u32, 0));
                }
                let enc = model::encode_vertices(bytes, bytes.len() / stride, stride)
                    .map_err(|e| CookError(format!("{what}: {e}")))?;
                while !morph_data.len().is_multiple_of(4) {
                    morph_data.push(0);
                }
                let at = morph_data.len() as u32;
                morph_data.extend_from_slice(&enc);
                Ok((at, enc.len() as u32))
            };
            let (data_offset, data_size) = put(&packed, stride)?;
            let (index_offset, index_size) = put(&indices, 4)?;
            morphs.push(MorphRow {
                primitive: index,
                mesh: m.index() as u32,
                vertex_count: vertex_count as u32,
                target_first,
                target_count: morph.len() as u32,
                normals: normals as u32,
                data_offset,
                data_size,
                moved,
                index_offset,
                index_size,
                copies: copies.len() as u32,
            });
        }
    }
    notes.push(format!(
        "#anim: {} nodes, {} skin(s) with {} joints, {} clip(s), {} skinned and {} morphed primitive(s)",
        order.rows.len(),
        skins.len(),
        joints.len(),
        clips.len(),
        skin_streams.len(),
        morphs.len()
    ));
    notes.push(store.describe());
    let hidden = hidden_at_rest(json.as_ref(), new_index);
    let (rig_offset, rig_len) = strings.add(settings.rig.as_deref().unwrap_or_default());
    let meta = AnimMeta {
        rig_offset,
        rig_len,
        hidden_count: hidden.len() as u32,
        node_count: order.rows.len() as u32,
        skin_count: skins.len() as u32,
        joint_count: joints.len() as u32,
        clip_count: clips.len() as u32,
        channel_count: store.channels.len() as u32,
        event_count: events.len() as u32,
        skin_stream_count: skin_streams.len() as u32,
        morph_count: morphs.len() as u32,
    };
    let mut w = BlobWriter::new(format::Animation::type_hash(), stamp);
    w.table("meta", &[meta], row_hash::<AnimMeta>())
        .table("nodes", &order.rows, row_hash::<NodeRow>())
        .table("hidden", &hidden, 0)
        .table("human_bones", &bones, row_hash::<HumanBoneRow>())
        .table("constraints", &constraints, row_hash::<NodeConstraintRow>())
        .table("follows", &shapes.follows, row_hash::<FollowRow>())
        .table("joint_shapes", &shapes.joints, row_hash::<JointShapesRow>())
        .table("shape_samples", &shapes.samples, 0)
        .table("skins", &skins, row_hash::<SkinRow>())
        .table("joints", &joints, 0)
        .table("inverse_binds", &inverse_binds, 0)
        .table("clips", &clips, row_hash::<ClipRow>())
        .table("channels", &store.channels, row_hash::<ChannelRow>())
        .table("samples", &store.samples, 0)
        .table("packed", &store.packed, 0)
        .table("events", &events, row_hash::<EventRow>())
        .table("skin_streams", &skin_streams, row_hash::<SkinStreamRow>())
        .raw("skin_data", skin_data, 16)
        .table("morphs", &morphs, row_hash::<MorphRow>())
        .table("targets", &targets, row_hash::<TargetRow>())
        .raw("morph_data", morph_data, 16)
        .raw("strings", strings.0, 1);
    if let Some(meshes) = json.as_ref().and_then(|j| j["meshes"].as_array()) {
        use og_anim::cooked::Wear;
        let wear: Vec<u8> = meshes
            .iter()
            .map(|m| match m["extras"]["ogWear"].as_str() {
                Some("top") => Wear::Top as u8,
                Some("bottom") => Wear::Bottom as u8,
                Some("rigid") => Wear::Rigid as u8,
                _ => Wear::Painted as u8,
            })
            .collect();
        if wear.iter().any(|&w| w != 0) {
            w.raw("wear", wear, 1);
        }
    }
    Ok((w.finish(), notes))
}

pub(crate) static RIG: KindDef = KindDef {
    name: "rig",
    extensions: &[],
    by_content: true,
    streams: false,
    plan: plan_rig,
};

fn plan_rig<'a>(
    cx: &Cx<'a>,
    _state: &mut PlanState,
    s: &'a Source,
    hash: [u8; 8],
    outs: &mut Vec<Out<'a>>,
) {
    let st = stamp(&[Area::Anim], &[b"rig", &hash]);
    outs.push((
        s.rel.clone(),
        format::Rig::NAME,
        st,
        Box::new(RigJob(&cx.rigs.maps[&s.rel].asset)),
    ));
}

/// A rig's one output.
struct RigJob<'a>(&'a og_anim::RigAsset);

impl Job for RigJob<'_> {
    fn cook(&self, p: &Planned, _: &Exec) -> Result<(Vec<u8>, Vec<String>), CookError> {
        cook_rig(self.0, p.stamp)
    }

    fn action(&self) -> crate::cook::ActionKey {
        crate::cook::ActionKey::content(format!("{:?}", self.0).as_bytes(), false)
    }
}

pub(crate) static MOTION_ACTION: KindDef = KindDef {
    name: "motion-action",
    extensions: &[],
    by_content: true,
    streams: false,
    plan: plan_motion_action,
};

fn plan_motion_action<'a>(
    _cx: &Cx<'a>,
    _state: &mut PlanState,
    s: &'a Source,
    hash: [u8; 8],
    outs: &mut Vec<Out<'a>>,
) {
    let Some(action) = &s.motion_action else {
        return;
    };
    // Reference bindings can change independently of the logical declaration.
    let st = stamp(
        &[Area::Anim],
        &[
            b"motion-action TS",
            &hash,
            action.source.as_bytes(),
            action.rig.as_bytes(),
        ],
    );
    outs.push((
        s.rel.clone(),
        format::MotionAction::NAME,
        st,
        Box::new(MotionActionJob(action)),
    ));
}

/// A motion action's one output.
struct MotionActionJob<'a>(&'a og_bundle::motion_action::MotionAction);

impl Job for MotionActionJob<'_> {
    fn cook(&self, p: &Planned, ex: &Exec) -> Result<(Vec<u8>, Vec<String>), CookError> {
        let MotionActionJob(action) = self;
        for id in [&action.source, &action.rig]
            .into_iter()
            .filter(|id| !id.is_empty())
        {
            if !ex.known.contains(id) {
                return Err(CookError(format!(
                    "motion-action asset '{id}' does not exist"
                )));
            }
        }
        Ok(cook_motion_action(action, p.stamp))
    }

    fn action(&self) -> crate::cook::ActionKey {
        crate::cook::ActionKey::input_set(
            &[
                ("source", self.0.source.as_bytes()),
                ("clip", self.0.clip.as_bytes()),
                ("rig", self.0.rig.as_bytes()),
            ],
            false,
        )
    }
}

/// A move has no output of its own: each model that names it cooks its clip.
pub(crate) static MOVE: KindDef = KindDef {
    name: "move",
    extensions: &[],
    by_content: true,
    streams: false,
    plan: plan_move,
};

fn plan_move<'a>(
    _cx: &Cx<'a>,
    _state: &mut PlanState,
    _s: &'a Source,
    _hash: [u8; 8],
    _outs: &mut Vec<Out<'a>>,
) {
}

/// og-motion-train's files (`.safetensors` of the shared contract:
/// `og-rig/1`, `og-motion-clip/1`, `og-lmm/1`, `og-embodied/2`,
/// `og-motor-skill/1`, `soma-handoff/1`), the MJCF bodies (`.xml`) MuJoCo
/// runs, the tracking policies on them (`.onnx`) and their reference
/// motions (`.npz`), read by og.motion: checked here (the skeleton, the rig,
/// a clip's tensors, a model's or a policy's networks, a policy's body as
/// JSON, an MJCF's `<mujoco>` root, an ONNX graph og.motion runs, a
/// reference's arrays; MuJoCo compiles an MJCF where it runs) and kept
/// whole.
pub(crate) static MOTION_FILE: KindDef = KindDef {
    name: "motion-file",
    extensions: &["safetensors", "xml", "onnx", "npz"],
    by_content: true,
    streams: false,
    plan: plan_motion_file,
};

fn plan_motion_file<'a>(
    _cx: &Cx<'a>,
    _state: &mut PlanState,
    s: &'a Source,
    hash: [u8; 8],
    outs: &mut Vec<Out<'a>>,
) {
    let st = stamp(&[Area::Anim], &[b"motion-file", &hash]);
    outs.push((
        s.rel.clone(),
        format::MotionFile::NAME,
        st,
        Box::new(MotionFileJob(s)),
    ));
}

/// A motion file's one output.
struct MotionFileJob<'a>(&'a Source);

impl Job for MotionFileJob<'_> {
    fn cook(&self, p: &Planned, _: &Exec) -> Result<(Vec<u8>, Vec<String>), CookError> {
        use og_anim::motion::ogm::{File, Handoff, Policy, Skill, embodied, handoff, skill};
        let bytes = &self.0.bytes;
        let bad = |e: &dyn std::fmt::Display| CookError(format!("{}: {e}", self.0.rel));
        let format_of = og_anim::motion::read_safetensors(bytes)
            .ok()
            .and_then(|(_, m)| m.get("format").cloned());
        let embodied = format_of.as_deref() == Some(embodied::FORMAT);
        let (format, what) = if self.0.rel.ends_with(".xml") {
            if !mjcf_root(bytes) {
                return Err(bad(&"an .xml motion file is an MJCF: its root is <mujoco>"));
            }
            (6, "MJCF body".to_string())
        } else if self.0.rel.ends_with(".onnx") {
            let p = og_anim::motion::ogm::Onnx::parse(bytes).map_err(|e| bad(&e))?;
            (
                7,
                format!(
                    "ONNX policy of {} inputs and {} outputs",
                    p.inputs, p.outputs
                ),
            )
        } else if self.0.rel.ends_with(".npz") {
            use og_anim::motion::ogm::live::Source;
            let description = match Source::parse(bytes).map_err(|e| bad(&e))? {
                Source::Live(db) => format!(
                    "live reference of {} frames, {} joints at 60 fps",
                    db.frames, db.joints
                ),
                Source::Clips(r) => format!(
                    "reference motion of {} clips, {} frames at {} fps",
                    r.starts.len(),
                    r.frames,
                    r.fps
                ),
            };
            (8, description)
        } else if format_of.as_deref() == Some(handoff::FORMAT) {
            Handoff::parse(bytes).map_err(|e| bad(&e))?;
            (5, format!("{} gate", handoff::FORMAT))
        } else if format_of.as_deref() == Some(skill::FORMAT) {
            let k = Skill::parse(bytes).map_err(|e| bad(&e))?;
            (
                4,
                format!(
                    "{} {} of {} actions at {} Hz",
                    k.family,
                    skill::FORMAT,
                    k.len(),
                    k.control_hz
                ),
            )
        } else if embodied {
            let p = Policy::parse(bytes).map_err(|e| bad(&e))?;
            if let Some(body) = &p.body {
                serde_json::from_str::<serde_json::Value>(body)
                    .map_err(|e| bad(&format!("the body is not JSON: {e}")))?;
            }
            let body = if p.body.is_some() { "with" } else { "without" };
            (
                3,
                format!(
                    "{} {} acting at {} Hz, {body} its body",
                    p.family,
                    embodied::FORMAT,
                    p.control_hz
                ),
            )
        } else {
            let file = File::parse(bytes).map_err(|e| bad(&e))?;
            let format = match &file {
                File::Rig(_) => 0,
                File::Clip(_) => 1,
                File::Model(_) => 2,
            };
            let what = match &file {
                File::Clip(c) => format!(
                    "{} clip '{}': {} frames of {} joints",
                    c.family,
                    c.name,
                    c.frames,
                    c.skeleton.len()
                ),
                other => format!(
                    "{} {} of {} joints",
                    other.family(),
                    other.format(),
                    other.skeleton().len()
                ),
            };
            (format, what)
        };
        let size = u32::try_from(bytes.len())
            .map_err(|_| CookError(format!("{}: a motion file is under 4 GiB", self.0.rel)))?;
        let mut w = BlobWriter::new(format::MotionFile::type_hash(), p.stamp);
        w.table(
            "meta",
            &[format::MotionFileMeta {
                format,
                bytes: size,
            }],
            format::row_hash::<format::MotionFileMeta>(),
        )
        .raw("file", bytes.clone(), 16);
        Ok((w.finish(), vec![what]))
    }

    fn action(&self) -> crate::cook::ActionKey {
        crate::cook::ActionKey::content(&self.0.bytes, false)
    }
}

/// Whether `xml`'s root element is `<mujoco>`, past its declaration and
/// comments.
fn mjcf_root(xml: &[u8]) -> bool {
    let mut rest = std::str::from_utf8(xml)
        .unwrap_or("")
        .trim_start_matches('\u{feff}');
    loop {
        rest = rest.trim_start();
        let skip = if rest.starts_with("<?") {
            rest.find("?>").map(|i| i + 2)
        } else if rest.starts_with("<!--") {
            rest.find("-->").map(|i| i + 3)
        } else {
            return rest.starts_with("<mujoco")
                && rest[7..].starts_with(|c: char| c == '>' || c == '/' || c.is_whitespace());
        };
        match skip {
            Some(i) => rest = &rest[i..],
            None => return false,
        }
    }
}

/// The kinds this module cooks.
pub(crate) static KINDS: &[&KindDef] = &[&RIG, &MOTION_ACTION, &MOVE, &MOTION_FILE];

#[cfg(test)]
mod tests {
    #[test]
    fn an_xml_motion_file_is_an_mjcf() {
        assert!(super::mjcf_root(b"<mujoco><worldbody/></mujoco>"));
        assert!(super::mjcf_root(
            b"\xef\xbb\xbf<?xml version=\"1.0\"?>\n<!-- a dog -->\n<mujoco model=\"dog\">"
        ));
        assert!(!super::mjcf_root(b"<mujocox/>"));
        assert!(!super::mjcf_root(b"<robot name=\"urdf\"/>"));
        assert!(!super::mjcf_root(b"<!-- unclosed <mujoco>"));
    }
}
