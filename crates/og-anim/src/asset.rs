//! Animation assets: skeletons (a glTF's node hierarchy with its skins) and
//! clips (channels resampled at a fixed rate). The cook writes them
//! (`og-cook`, the `<model>#anim` blob); the loaders build these types; the
//! host registers them with [`crate::AnimationSystem`] under a handle.

use crate::samples::{Samples, words_per_key};
use crate::xform::{Trs, nlerp, unit};
use og_core::glam::{Mat4, Quat, Vec3};
use og_core::{Error, ErrorKind, Result};

/// "None" in a `u32` index.
pub const NONE: u32 = u32::MAX;
/// Broadcast blendshape weights to all morph meshes on a model (`Blendshapes.mesh < 0`).
pub const ALL_MESHES: u32 = u32::MAX - 1;

/// One node of a skeleton, in topological order (a parent precedes its children).
#[derive(Clone, Debug, PartialEq)]
pub struct SkeletonNode {
    pub name: String,
    /// The parent's index, or [`NONE`] for a root.
    pub parent: u32,
    /// The rest (bind-time) local transform, glTF's node TRS.
    pub rest: Trs,
    /// The glTF mesh this node draws, or [`NONE`].
    pub mesh: u32,
}

/// A glTF skin: the joints a skinned mesh's vertices name, and their
/// inverse bind matrices.
#[derive(Clone, Debug, PartialEq)]
pub struct Skin {
    pub name: String,
    /// Node indices, in the order vertices' `JOINTS_0` index them.
    pub joints: Vec<u32>,
    /// One per joint: model space to the joint's bind space.
    pub inverse_bind: Vec<Mat4>,
}

/// A rig: every node of a glTF (joints and the nodes between them) and its skins.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SkeletonAsset {
    pub nodes: Vec<SkeletonNode>,
    pub skins: Vec<Skin>,
    /// Humanoid roles declared by the source, independent of node names.
    pub human_bones: Vec<og_bundle::format::HumanBoneRow>,
    /// VRM rotation drivers in evaluation order, independent of skin membership.
    pub constraints: Vec<og_bundle::format::NodeConstraintRow>,
    /// Bones that lift with their child, and shapes sampled over joints'
    /// poses: the model's own table, empty for most.
    pub follows: Vec<og_bundle::format::FollowRow>,
    pub joint_shapes: Vec<og_bundle::format::JointShapesRow>,
    pub shape_samples: Vec<[f32; 3]>,
    /// The nodes hidden at rest (glTF `KHR_node_visibility` `visible:
    /// false`), ascending; every other node is visible at rest. A
    /// visibility channel sets a node's flag; a hidden node's primitives,
    /// and its descendants', are not drawn ([`SkeletonAsset::drawn`]).
    pub hidden: Vec<u32>,
    /// Morph target names from glTF `mesh.extras.targetNames`, in target index order.
    pub morph_names: Vec<String>,
}

impl SkeletonAsset {
    /// Checks the hierarchy (parents precede children) and the skins.
    pub fn validate(&self) -> Result<()> {
        for (i, n) in self.nodes.iter().enumerate() {
            if n.parent != NONE && n.parent as usize >= i {
                return Err(invalid(format!(
                    "skeleton node {i} '{}': its parent {} does not precede it",
                    n.name, n.parent
                )));
            }
        }
        let mut roles = [false; crate::HUMAN_BONE_COUNT];
        for (i, row) in self.human_bones.iter().enumerate() {
            if row.node as usize >= self.nodes.len()
                || row.bone as usize >= roles.len()
                || std::mem::replace(&mut roles[row.bone as usize], true)
                || self.human_bones[..i].iter().any(|r| r.node == row.node)
            {
                return Err(invalid(format!(
                    "invalid or duplicate humanoid mapping {row:?}"
                )));
            }
        }
        for c in &self.constraints {
            use og_bundle::format::node_constraint::{AIM, ROLL, ROTATION};
            if c.node == c.source
                || c.node.max(c.source) as usize >= self.nodes.len()
                || !(0.0..=1.0).contains(&c.weight)
                || !matches!((c.kind, c.axis), (ROTATION, 0) | (ROLL, 1..=3) | (AIM, -3..=-1 | 1..=3))
            {
                return Err(invalid(format!("invalid node constraint {c:?}")));
            }
        }
        self.check_pose_shapes().map_err(invalid)?;
        for (s, skin) in self.skins.iter().enumerate() {
            if skin.joints.len() != skin.inverse_bind.len() {
                return Err(invalid(format!(
                    "skin {s}: {} joints but {} inverse bind matrices",
                    skin.joints.len(),
                    skin.inverse_bind.len()
                )));
            }
            if let Some(j) = skin
                .joints
                .iter()
                .find(|&&j| j as usize >= self.nodes.len())
            {
                return Err(invalid(format!(
                    "skin {s}: joint node {j} is past the {} nodes",
                    self.nodes.len()
                )));
            }
        }
        if self.hidden.windows(2).any(|w| w[0] >= w[1])
            || self
                .hidden
                .last()
                .is_some_and(|&h| h as usize >= self.nodes.len())
        {
            return Err(invalid(format!(
                "the hidden nodes {:?} are not ascending node indices below {}",
                self.hidden,
                self.nodes.len()
            )));
        }
        Ok(())
    }

    /// The rest pose: every node's rest transform.
    pub fn rest_pose(&self) -> Vec<Trs> {
        self.nodes.iter().map(|n| n.rest).collect()
    }

    /// Zero-based morph target index for `name`, or `None` if unknown.
    pub fn morph_index(&self, name: &str) -> Option<u32> {
        if name.is_empty() {
            return None;
        }
        self.morph_names
            .iter()
            .position(|n| n == name)
            .map(|i| i as u32)
    }

    /// Every node's visibility at rest: false for [`SkeletonAsset::hidden`].
    pub fn rest_visibility(&self) -> Vec<bool> {
        let mut v = Vec::new();
        self.rest_visibility_into(&mut v);
        v
    }

    /// [`SkeletonAsset::rest_visibility`] into `out`, keeping its buffer.
    pub(crate) fn rest_visibility_into(&self, out: &mut Vec<bool>) {
        out.clear();
        out.resize(self.nodes.len(), true);
        for &h in &self.hidden {
            out[h as usize] = false;
        }
    }

    /// Which nodes are drawn for per-node flags `visible` (a pose's): a
    /// node is drawn when it and every ancestor is visible, as
    /// `KHR_node_visibility` and three.js's `Object3D.visible` read a
    /// hierarchy.
    pub fn drawn(&self, visible: &[bool]) -> Vec<bool> {
        let mut out: Vec<bool> = Vec::with_capacity(self.nodes.len());
        self.drawn_into(visible, &mut out);
        out
    }

    /// [`SkeletonAsset::drawn`] into `out`, keeping its buffer.
    pub fn drawn_into(&self, visible: &[bool], out: &mut Vec<bool>) {
        out.clear();
        for (i, n) in self.nodes.iter().enumerate() {
            let own = visible.get(i).copied().unwrap_or(true);
            out.push(own && (n.parent == NONE || out[n.parent as usize]));
        }
    }

    /// The index of the node called `name`.
    pub fn node(&self, name: &str) -> Option<u32> {
        self.nodes
            .iter()
            .position(|n| n.name == name)
            .map(|i| i as u32)
    }

    /// The node of joint `joint` of skin `skin`; without skins, joint `j` is node `j`.
    pub fn joint_node(&self, skin: u32, joint: u32) -> Option<u32> {
        match self.skins.get(skin as usize) {
            Some(s) => s.joints.get(joint as usize).copied(),
            None if self.skins.is_empty() && (joint as usize) < self.nodes.len() => Some(joint),
            None => None,
        }
    }

    /// Model-space transforms of a pose (uniform-scale composition).
    pub fn model_space(&self, pose: &[Trs]) -> Vec<Trs> {
        let mut out: Vec<Trs> = Vec::with_capacity(pose.len());
        for (i, n) in self.nodes.iter().enumerate() {
            let local = pose[i];
            let m = if n.parent == NONE {
                local
            } else {
                out[n.parent as usize].mul(&local)
            };
            out.push(m);
        }
        out
    }

    /// Model-space matrices of a pose (exact glTF composition).
    pub fn model_matrices(&self, pose: &[Trs]) -> Vec<Mat4> {
        let mut out: Vec<Mat4> = Vec::with_capacity(pose.len());
        self.model_matrices_into(pose, &mut out);
        out
    }

    /// [`SkeletonAsset::model_matrices`] into `out`, keeping its buffer.
    pub fn model_matrices_into(&self, pose: &[Trs], out: &mut Vec<Mat4>) {
        out.clear();
        for (i, n) in self.nodes.iter().enumerate() {
            let local = pose[i].to_mat4();
            let m = if n.parent == NONE {
                local
            } else {
                out[n.parent as usize] * local
            };
            out.push(m);
        }
    }

    /// The joint palette of skin `skin` for a pose: per joint, its model
    /// matrix times its inverse bind matrix (glTF's joint matrix, in the
    /// skeleton's model space).
    pub fn palette(&self, skin: u32, pose: &[Trs], out: &mut Vec<Mat4>) {
        self.palette_from_model(skin, &self.model_matrices(pose), out);
    }

    /// The joint of `skin` that `node` is or hangs from, and what takes a
    /// place in the model at rest to the same place in that joint's bind
    /// space: times the joint's palette matrix, it goes where the joint does.
    pub fn joint_over(&self, skin: u32, node: u32) -> Option<(u32, Mat4)> {
        let skin = self.skins.get(skin as usize)?;
        let mut over = node;
        let joint = loop {
            if let Some(j) = skin.joints.iter().position(|&j| j == over) {
                break j;
            }
            over = self.nodes.get(over as usize)?.parent;
        };
        let rest: Vec<_> = self.nodes.iter().map(|n| n.rest).collect();
        let at = self.model_matrices(&rest)[over as usize];
        let bind = skin.inverse_bind.get(joint)?.inverse();
        Some((joint as u32, bind * at.inverse()))
    }

    /// A palette from posed node matrices already computed for sockets or
    /// presentation; inverse bind is applied only here, after posing.
    pub fn palette_from_model(&self, skin: u32, model: &[Mat4], out: &mut Vec<Mat4>) {
        out.clear();
        let Some(skin) = self.skins.get(skin as usize) else {
            return;
        };
        out.extend(
            skin.joints
                .iter()
                .zip(&skin.inverse_bind)
                .map(|(&j, ibm)| model[j as usize] * *ibm),
        );
    }
}

/// What a channel animates.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum ChannelPath {
    Translation,
    Rotation,
    Scale,
    /// Morph-target weights of the node's mesh (one lane per target).
    Weights,
    /// Whether the node (and what is under it) is drawn: one lane, 1
    /// visible and 0 hidden, always held (STEP). A blend of visibilities
    /// takes the flag of its heaviest input (`Pose::lerp_to`).
    Visibility,
}

impl ChannelPath {
    pub fn code(self) -> u32 {
        match self {
            ChannelPath::Translation => 0,
            ChannelPath::Rotation => 1,
            ChannelPath::Scale => 2,
            ChannelPath::Weights => 3,
            ChannelPath::Visibility => 4,
        }
    }

    pub fn from_code(code: u32) -> Option<ChannelPath> {
        Some(match code {
            0 => ChannelPath::Translation,
            1 => ChannelPath::Rotation,
            2 => ChannelPath::Scale,
            3 => ChannelPath::Weights,
            4 => ChannelPath::Visibility,
            _ => return None,
        })
    }
}

/// One animated property, sampled at the clip's rate.
#[derive(Clone, Debug, PartialEq)]
pub struct Channel {
    /// The target node's index in the source glTF (cooked topological order).
    pub node: u32,
    /// The target node's name: clips bind to a skeleton by name, then by index.
    pub node_name: String,
    pub path: ChannelPath,
    /// The source sampler was STEP: hold each sample until the next one.
    pub step: bool,
    /// Floats per sample (3 translation/scale, 4 rotation xyzw, n weights,
    /// 1 visibility).
    pub lanes: u32,
    /// The frames: `frames × lanes` floats, one constant sample, or the
    /// cooked quantised keys sampled where they lie ([`Samples`]).
    pub samples: Samples,
}

impl Channel {
    /// Lane `k` of frame `i`.
    pub fn lane(&self, i: usize, k: usize) -> f32 {
        let lanes = self.lanes as usize;
        match &self.samples {
            Samples::F32(v) => v[i * lanes + k],
            Samples::Constant(v) => v[k],
            Samples::Quantized(q) if self.path == ChannelPath::Rotation => q.quat(self.step, i)[k],
            Samples::Quantized(q) => q.lane(lanes, self.step, i, k),
        }
    }

    /// Lanes `0..out.len()` of frame `i` (as [`Channel::lane`]; a quantised
    /// frame is located among its keys once).
    #[inline]
    fn lanes_into(&self, i: usize, out: &mut [f32]) {
        match &self.samples {
            Samples::Constant(v) => out.copy_from_slice(&v[..out.len()]),
            Samples::F32(v) => {
                let start = i * self.lanes as usize;
                out.copy_from_slice(&v[start..start + out.len()]);
            }
            Samples::Quantized(q) if self.path == ChannelPath::Rotation => {
                out.copy_from_slice(&q.quat(self.step, i)[..out.len()]);
            }
            Samples::Quantized(q) => q.lanes(self.lanes as usize, self.step, i, out),
        }
    }

    /// Lanes 0..3 of frame `i` (a translation or scale).
    fn vec3(&self, i: usize) -> Vec3 {
        let mut v = [0.0; 3];
        self.lanes_into(i, &mut v);
        Vec3::from_array(v)
    }

    /// Frame `i` of a rotation channel, `[x, y, z, w]`.
    fn rotation(&self, i: usize) -> [f32; 4] {
        let mut v = [0.0; 4];
        self.lanes_into(i, &mut v);
        v
    }

    /// Every frame as f32, `frames × lanes` (what a decoder writing the
    /// frames out gives; sampling reads the same values).
    pub fn decoded(&self, frames: u32) -> Vec<f32> {
        let lanes = self.lanes as usize;
        let mut out = Vec::with_capacity(frames as usize * lanes);
        for i in 0..frames as usize {
            if self.path == ChannelPath::Rotation && lanes == 4 {
                out.extend_from_slice(&self.rotation(i));
            } else {
                out.extend((0..lanes).map(|k| self.lane(i, k)));
            }
        }
        out
    }

    /// Checks the storage holds `frames` frames of `lanes` lanes.
    fn check_samples(&self, frames: u32) -> std::result::Result<(), String> {
        let lanes = self.lanes as usize;
        let n = frames as usize;
        match &self.samples {
            Samples::F32(v) if v.len() != n * lanes => Err(format!(
                "{} floats, expected {frames} frames × {lanes} lanes",
                v.len()
            )),
            Samples::Constant(v) if v.len() != lanes => Err(format!(
                "a constant of {} floats, expected {lanes}",
                v.len()
            )),
            Samples::Quantized(q) => {
                let rotation = self.path == ChannelPath::Rotation;
                let per = words_per_key(self.lanes, rotation);
                let keys = q.words.len() / per;
                if keys == 0 || q.words.len() % per != 0 || keys > n || n > usize::from(u16::MAX) {
                    return Err(format!(
                        "{} quantised words for {n} frames of {lanes} lanes",
                        q.words.len()
                    ));
                }
                if q.range.len() != if rotation { 0 } else { 2 * lanes } {
                    return Err(format!("{} range floats for {lanes} lanes", q.range.len()));
                }
                if q.frames.is_empty() {
                    if keys != n {
                        return Err(format!("{keys} keys without key frames for {n} frames"));
                    }
                } else if q.frames.len() != keys
                    || q.frames[0] != 0
                    || usize::from(q.frames[keys - 1]) != n - 1
                    || q.frames.windows(2).any(|w| w[1] <= w[0])
                {
                    return Err(
                        "quantised key frames are not ascending from 0 to the last frame".into(),
                    );
                }
                Ok(())
            }
            _ => Ok(()),
        }
    }
}

/// A named marker at a time of a clip.
#[derive(Clone, Debug, PartialEq)]
pub struct ClipEvent {
    /// At most 64 bytes of UTF-8 (it travels in `og.AnimationEvent.name`).
    pub name: String,
    /// Seconds from the clip's start, within `[0, duration]`.
    pub time: f32,
}

/// A clip: channels resampled at `rate` samples per second, from 0 to
/// `duration` (the last sample is at `duration` exactly).
#[derive(Clone, Debug, PartialEq)]
pub struct ClipAsset {
    pub name: String,
    /// Seconds.
    pub duration: f32,
    /// The resampling rate (samples per second).
    pub rate: f32,
    /// The source's own key rate (1 / its smallest key interval), as authored.
    pub source_rate: f32,
    pub placement: og_bundle::format::ClipPlacement,
    /// Samples per channel: `ceil(duration × rate) + 1`, at least 1.
    pub frames: u32,
    pub channels: Vec<Channel>,
    /// Sorted by time.
    pub events: Vec<ClipEvent>,
}

impl ClipAsset {
    /// Whether the clip's travel was taken out and recorded as its velocity.
    pub fn in_place(&self) -> bool {
        self.placement.velocity_x != 0. || self.placement.velocity_z != 0.
    }
}

/// The sample pair and blend factor for a time.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FramePos {
    pub i0: usize,
    pub i1: usize,
    pub frac: f32,
}

impl ClipAsset {
    /// The frame count `rate` and `duration` imply.
    pub fn frames_for(duration: f32, rate: f32) -> u32 {
        let n = (duration as f64 * rate as f64 - 1e-4).ceil().max(0.0) as u32;
        n + 1
    }

    pub fn validate(&self) -> Result<()> {
        let what = |r: String| invalid(format!("clip '{}': {r}", self.name));
        if !(self.rate > 0.0 && self.rate.is_finite()) {
            return Err(what(format!("rate {} is not positive", self.rate)));
        }
        if !(self.duration >= 0.0 && self.duration.is_finite()) {
            return Err(what(format!("duration {} is not finite", self.duration)));
        }
        if self.frames != ClipAsset::frames_for(self.duration, self.rate) {
            return Err(what(format!(
                "{} frames for {} s at {} Hz (expected {})",
                self.frames,
                self.duration,
                self.rate,
                ClipAsset::frames_for(self.duration, self.rate)
            )));
        }
        for (c, ch) in self.channels.iter().enumerate() {
            let lanes = match ch.path {
                ChannelPath::Translation | ChannelPath::Scale => 3,
                ChannelPath::Rotation => 4,
                ChannelPath::Weights => ch.lanes.max(1),
                ChannelPath::Visibility => 1,
            };
            if ch.lanes != lanes {
                return Err(what(format!(
                    "channel {c} has {} lanes, a {:?} channel has {lanes}",
                    ch.lanes, ch.path
                )));
            }
            if let Err(r) = ch.check_samples(self.frames) {
                return Err(what(format!("channel {c}: {r}")));
            }
            if ch.path == ChannelPath::Visibility
                && (!ch.step
                    || (0..self.frames as usize).any(|i| {
                        let v = ch.lane(i, 0);
                        v != 0.0 && v != 1.0
                    }))
            {
                return Err(what(format!(
                    "channel {c} is a visibility channel: it is STEP and holds 0 (hidden) or 1 (visible)"
                )));
            }
        }
        for e in &self.events {
            if e.name.is_empty() || e.name.len() > 64 || e.name.contains('\0') {
                return Err(what(format!(
                    "event '{}' must be 1..=64 bytes without NUL",
                    e.name
                )));
            }
            if !(0.0..=self.duration).contains(&e.time) {
                return Err(what(format!(
                    "event '{}' at {} s is outside 0..={}",
                    e.name, e.time, self.duration
                )));
            }
        }
        if self.events.windows(2).any(|w| w[0].time > w[1].time) {
            return Err(what("events are not sorted by time".into()));
        }
        Ok(())
    }

    /// The samples around `t` (clamped to `[0, duration]`). Times within a
    /// thousandth of a frame of a sample land on it, so a time computed as
    /// `i / rate` reads sample `i` exactly.
    pub fn frame_pos(&self, t: f32) -> FramePos {
        let last = self.frames.saturating_sub(1) as usize;
        let t = t.clamp(0.0, self.duration);
        let x = t * self.rate;
        let i = ((x + 1e-3).floor().max(0.0) as usize).min(last);
        if i >= last {
            return FramePos {
                i0: last,
                i1: last,
                frac: 0.0,
            };
        }
        let t0 = i as f32 / self.rate;
        let t1 = ((i + 1) as f32 / self.rate).min(self.duration);
        let span = t1 - t0;
        let frac = if span > 0.0 {
            ((t - t0) / span).clamp(0.0, 1.0)
        } else {
            0.0
        };
        FramePos {
            i0: i,
            i1: i + 1,
            frac,
        }
    }

    /// Bytes every channel's frames take in memory (for a clip loaded from
    /// a blob, its share of the blob's `samples` and `packed` sections).
    pub fn sample_bytes(&self) -> usize {
        self.channels.iter().map(|c| c.samples.bytes()).sum()
    }

    /// A translation or scale channel at `p`.
    #[inline]
    pub fn vec3(ch: &Channel, p: FramePos) -> Vec3 {
        if ch.step || p.frac == 0.0 {
            return ch.vec3(p.i0);
        }
        // Reuse the key, not the result: interpolation can change signed zero.
        let (a, b) = if let Samples::Constant(v) = &ch.samples {
            let value = Vec3::from_slice(v);
            (value, value)
        } else {
            (ch.vec3(p.i0), ch.vec3(p.i1))
        };
        a + (b - a) * p.frac
    }

    /// A rotation channel at `p` (normalised lerp between samples).
    #[inline]
    pub fn quat(ch: &Channel, p: FramePos) -> Quat {
        let q = |i| Quat::from_array(ch.rotation(i));
        if ch.step || p.frac == 0.0 {
            return unit(q(p.i0));
        }
        // Even equal endpoints can round differently in nlerp than in unit.
        let (a, b) = if let Samples::Constant(v) = &ch.samples {
            let value = Quat::from_slice(v);
            (value, value)
        } else {
            (q(p.i0), q(p.i1))
        };
        nlerp(a, b, p.frac)
    }

    /// A visibility channel at `p`: the sample held from `p.i0`.
    pub fn visible(ch: &Channel, p: FramePos) -> bool {
        ch.lane(p.i0, 0) != 0.0
    }

    /// Lanes `0..out.len()` of a weights channel at `p` (at most
    /// [`crate::schema::BLENDSHAPES`]).
    pub fn weights(ch: &Channel, p: FramePos, out: &mut [f32]) {
        ch.lanes_into(p.i0, out);
        if ch.step || p.frac == 0.0 {
            return;
        }
        let mut b = [0.0; crate::schema::BLENDSHAPES];
        let b = &mut b[..out.len()];
        ch.lanes_into(p.i1, b);
        for (a, b) in out.iter_mut().zip(b.iter()) {
            *a += (*b - *a) * p.frac;
        }
    }
}

fn invalid(reason: String) -> Error {
    Error::new(ErrorKind::Invalid, reason)
}

/// Which skeleton node each channel of a clip drives ([`NONE`]: unbound).
/// By name first, then by index when the names agree or are empty.
pub fn bind(skeleton: &SkeletonAsset, clip: &ClipAsset) -> Vec<u32> {
    clip.channels
        .iter()
        .map(|ch| {
            let by_index = skeleton.nodes.get(ch.node as usize);
            if by_index.is_some_and(|n| n.name == ch.node_name) {
                return ch.node;
            }
            if !ch.node_name.is_empty() {
                if let Some(i) = skeleton.node(&ch.node_name) {
                    return i;
                }
                return NONE;
            }
            if by_index.is_some() { ch.node } else { NONE }
        })
        .collect()
}
