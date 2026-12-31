//! Poses and the operations the system composes them with: sampling a clip,
//! blending, additive layering, root-motion extraction and clip markers.
//!
//! **Visibility.** A pose carries a visible flag per node (a visibility
//! channel's, else the skeleton's rest visibility). It is a flag, not a
//! quantity, so blends choose rather than mix: a blend of two poses takes
//! the flag of the heavier (`lerp_to` by `t`: the other pose's from
//! `t ≥ 0.5`, per node by `t · mask` for a masked layer), a blend of many
//! ([`Blend`]) the flag of the heaviest input, the later on a tie; an
//! additive layer sets a node's flag to its clip's where the clip's frame
//! differs from its reference frame (the layer toggles it) and the layer's
//! weight there is at least 0.5. A cross-fade between two mesh-swap clips
//! therefore swaps at its middle instead of drawing both frames at once.

use crate::asset::{ChannelPath, ClipAsset, NONE, SkeletonAsset};
use crate::schema::{BLENDSHAPES, ROOT_MOTION_FULL, ROOT_MOTION_OFF, ROOT_MOTION_PLANAR};
use crate::xform::{Trs, nlerp, twist_y};
use og_core::glam::{Quat, Vec3};

/// Every node's local transform and visible flag, plus the blendshape
/// weights of one mesh.
#[derive(Clone, Debug, PartialEq)]
pub struct Pose {
    pub nodes: Vec<Trs>,
    pub weights: [f32; BLENDSHAPES],
    /// Per node: drawn unless false (with its ancestors',
    /// [`SkeletonAsset::drawn`]).
    pub visible: Vec<bool>,
}

impl Pose {
    pub fn rest(skeleton: &SkeletonAsset) -> Pose {
        let mut pose = Pose::empty();
        pose.set_rest(skeleton);
        pose
    }

    /// No nodes: a buffer [`Pose::set_rest`] fills.
    pub(crate) fn empty() -> Pose {
        Pose {
            nodes: Vec::new(),
            weights: [0.0; BLENDSHAPES],
            visible: Vec::new(),
        }
    }

    /// Makes `self` the skeleton's rest pose, keeping its buffers.
    pub(crate) fn set_rest(&mut self, skeleton: &SkeletonAsset) {
        self.nodes.clear();
        self.nodes.extend(skeleton.nodes.iter().map(|n| n.rest));
        self.weights = [0.0; BLENDSHAPES];
        skeleton.rest_visibility_into(&mut self.visible);
    }

    /// Moves `self` towards `other` by `t`; the visible flags are
    /// `other`'s from `t ≥ 0.5`.
    pub fn lerp_to(&mut self, other: &Pose, t: f32) {
        if t <= 0.0 {
            return;
        }
        if t >= 1.0 {
            self.clone_from(other);
            return;
        }
        self.lerp_values(other, t);
        if t >= 0.5 {
            self.visible.clone_from(&other.visible);
        }
    }

    /// [`Pose::lerp_to`] without the visible flags.
    fn lerp_values(&mut self, other: &Pose, t: f32) {
        for (a, b) in self.nodes.iter_mut().zip(&other.nodes) {
            *a = a.lerp(b, t);
        }
        for (a, b) in self.weights.iter_mut().zip(&other.weights) {
            *a += (*b - *a) * t;
        }
    }

    /// [`Pose::lerp_to`] with node `i` moved by `t · mask[i]` (blendshape
    /// weights by `t`), taking `other`'s flag where that is at least 0.5.
    pub fn lerp_to_masked(&mut self, other: &Pose, t: f32, mask: &[f32]) {
        if t <= 0.0 {
            return;
        }
        for (i, ((a, b), &m)) in self
            .nodes
            .iter_mut()
            .zip(&other.nodes)
            .zip(mask)
            .enumerate()
        {
            let k = t * m;
            if k >= 1.0 {
                *a = *b;
            } else if k > 0.0 {
                *a = a.lerp(b, k);
            }
            if k >= 0.5
                && let (Some(v), Some(&o)) = (self.visible.get_mut(i), other.visible.get(i))
            {
                *v = o;
            }
        }
        let t = t.min(1.0);
        for (a, b) in self.weights.iter_mut().zip(&other.weights) {
            *a += (*b - *a) * t;
        }
    }

    /// [`Pose::add`] with node `i`'s difference scaled by `w · mask[i]`
    /// (blendshape weights by `w`).
    pub fn add_masked(&mut self, pose: &Pose, reference: &Pose, w: f32, mask: &[f32]) {
        if w <= 0.0 {
            return;
        }
        for (i, (((base, p), r), &m)) in self
            .nodes
            .iter_mut()
            .zip(&pose.nodes)
            .zip(&reference.nodes)
            .zip(mask)
            .enumerate()
        {
            if m > 0.0 {
                add_node(base, p, r, w * m);
                if w * m >= 0.5 {
                    toggle(&mut self.visible, pose, reference, i);
                }
            }
        }
        self.add_weights(pose, reference, w);
    }

    /// Adds `pose`'s difference from `reference`, scaled by `w`.
    pub fn add(&mut self, pose: &Pose, reference: &Pose, w: f32) {
        if w <= 0.0 {
            return;
        }
        for ((base, p), r) in self.nodes.iter_mut().zip(&pose.nodes).zip(&reference.nodes) {
            add_node(base, p, r, w);
        }
        if w >= 0.5 {
            for i in 0..self.visible.len() {
                toggle(&mut self.visible, pose, reference, i);
            }
        }
        self.add_weights(pose, reference, w);
    }

    fn add_weights(&mut self, pose: &Pose, reference: &Pose, w: f32) {
        for ((b, p), r) in self
            .weights
            .iter_mut()
            .zip(&pose.weights)
            .zip(&reference.weights)
        {
            *b += (*p - *r) * w;
        }
    }
}

/// An additive layer's visibility: node `i` takes `pose`'s flag where it
/// differs from `reference`'s.
fn toggle(visible: &mut [bool], pose: &Pose, reference: &Pose, i: usize) {
    if let (Some(v), Some(&p), Some(&r)) = (
        visible.get_mut(i),
        pose.visible.get(i),
        reference.visible.get(i),
    ) && p != r
    {
        *v = p;
    }
}

/// Adds `p`'s difference from `r` to `base`, scaled by `w`.
fn add_node(base: &mut Trs, p: &Trs, r: &Trs, w: f32) {
    base.translation += (p.translation - r.translation) * w;
    let dr = r.rotation.conjugate() * p.rotation;
    base.rotation = crate::xform::unit(base.rotation * nlerp(Quat::IDENTITY, dr, w));
    let ds = Vec3::new(
        ratio(p.scale.x, r.scale.x),
        ratio(p.scale.y, r.scale.y),
        ratio(p.scale.z, r.scale.z),
    );
    base.scale *= Vec3::ONE + (ds - Vec3::ONE) * w;
}

fn ratio(a: f32, b: f32) -> f32 {
    if b == 0.0 { 1.0 } else { a / b }
}

/// Accumulates weighted poses (and root deltas) into their normalised blend,
/// in submission order; the visible flags are the heaviest pose's (the
/// later of equal weights).
pub struct Blend {
    pub pose: Option<Pose>,
    pub delta: Trs,
    total: f32,
    /// The weight of the pose the flags came from.
    heaviest: f32,
    /// The buffer every pose after the first is written into.
    scratch: Option<Pose>,
    /// Reusable primary pose buffer kept across [`Blend::reset`] calls.
    primary_buf: Option<Pose>,
    /// Whether it blends poses or root deltas alone (`pose` stays `None`).
    posing: bool,
}

impl Default for Blend {
    fn default() -> Self {
        Self::new()
    }
}

impl Blend {
    pub fn new() -> Blend {
        Blend {
            pose: None,
            delta: Trs::IDENTITY,
            total: 0.0,
            heaviest: 0.0,
            scratch: None,
            primary_buf: None,
            posing: true,
        }
    }

    /// Resets accumulation state while retaining internal pose buffer capacities.
    pub fn reset(&mut self, posing: bool) {
        if let Some(p) = self.pose.take() {
            self.primary_buf = Some(p);
        }
        self.delta = Trs::IDENTITY;
        self.total = 0.0;
        self.heaviest = 0.0;
        self.posing = posing;
    }

    /// Whether anything of weight was pushed.
    pub fn pushed(&self) -> bool {
        self.total > 0.0
    }

    /// Adds the pose `fill` writes (all of it: its buffer holds whatever it
    /// held) with root delta `delta` at weight `w`; `fill` is not called
    /// for a pose of no weight.
    pub fn push_with(&mut self, delta: Trs, w: f32, fill: impl FnOnce(&mut Pose)) {
        if w <= 0.0 {
            return;
        }
        let t = w / (self.total + w);
        if !self.posing {
            self.delta = if self.total > 0.0 {
                self.delta.lerp(&delta, t)
            } else {
                delta
            };
            self.total += w;
            return;
        }
        match &mut self.pose {
            None => {
                let mut pose = self.primary_buf.take().unwrap_or_else(Pose::empty);
                fill(&mut pose);
                self.pose = Some(pose);
                self.delta = delta;
                self.heaviest = w;
            }
            Some(p) => {
                let pose = self.scratch.get_or_insert_with(Pose::empty);
                fill(pose);
                if t >= 1.0 {
                    p.clone_from(pose);
                } else {
                    p.lerp_values(pose, t);
                }
                if w >= self.heaviest {
                    p.visible.clone_from(&pose.visible);
                    self.heaviest = w;
                }
                self.delta = self.delta.lerp(&delta, t);
            }
        }
        self.total += w;
    }
}

/// How a skeleton's root motion is extracted. With `off` nothing is
/// extracted: the root's horizontal travel is pinned to its rest place, so
/// a travelling clip plays in place, and the entity does not move. A clip
/// already made in place ([`ClipAsset::in_place`]) keeps its root's sway.
#[derive(Clone, Debug)]
pub struct RootMotion {
    pub mode: u32,
    pub node: u32,
    /// The root's ancestors and itself, top first.
    pub chain: Vec<u32>,
    /// Inclusive node index bounds of `chain`, for fast channel rejection.
    min_node: u32,
    max_node: u32,
    /// The planar part of the root's rest transform in model space.
    pub reference: Trs,
}

impl RootMotion {
    pub fn new(skeleton: &SkeletonAsset, node: u32, mode: u32) -> RootMotion {
        let mut chain = vec![node];
        let mut n = node;
        while skeleton.nodes[n as usize].parent != NONE {
            n = skeleton.nodes[n as usize].parent;
            chain.push(n);
        }
        chain.reverse();
        let min_node = chain.iter().copied().min().unwrap_or(u32::MAX);
        let max_node = chain.iter().copied().max().unwrap_or(0);
        let mut rm = RootMotion {
            mode,
            node,
            chain,
            min_node,
            max_node,
            reference: Trs::IDENTITY,
        };
        let rest = skeleton.rest_pose();
        let m = rm.model_of(&rest);
        rm.reference = rm.planar(&m);
        rm
    }

    /// The root's model-space transform in a full pose.
    fn model_of(&self, pose: &[Trs]) -> Trs {
        let mut m = Trs::IDENTITY;
        for &n in &self.chain {
            m = m.mul(&pose[n as usize]);
        }
        m
    }

    /// The part of a model-space transform root motion moves the entity by
    /// (for `off`, the part the pose is pinned by: its horizontal travel
    /// alone, so the root keeps its height and its turns).
    fn planar(&self, m: &Trs) -> Trs {
        if self.mode == ROOT_MOTION_FULL {
            Trs::new(m.translation, m.rotation, Vec3::ONE)
        } else if self.mode == ROOT_MOTION_OFF {
            Trs::new(
                Vec3::new(m.translation.x, 0.0, m.translation.z),
                Quat::IDENTITY,
                Vec3::ONE,
            )
        } else {
            Trs::new(
                Vec3::new(m.translation.x, 0.0, m.translation.z),
                twist_y(m.rotation),
                Vec3::ONE,
            )
        }
    }

    /// The root's model transform when `clip` is sampled at `t` (only the
    /// chain's channels are read).
    fn sample_model(
        &self,
        skeleton: &SkeletonAsset,
        clip: &ClipAsset,
        binding: &[u32],
        t: f32,
    ) -> Trs {
        let len = self.chain.len();
        let mut stack_local = [Trs::IDENTITY; 16];
        let mut heap_local = Vec::new();
        let local: &mut [Trs] = if len <= stack_local.len() {
            for (dst, &n) in stack_local[..len].iter_mut().zip(&self.chain) {
                *dst = skeleton.nodes[n as usize].rest;
            }
            &mut stack_local[..len]
        } else {
            heap_local.extend(self.chain.iter().map(|&n| skeleton.nodes[n as usize].rest));
            &mut heap_local
        };
        let p = clip.frame_pos(t);
        for (ch, &node) in clip.channels.iter().zip(binding) {
            if node < self.min_node || node > self.max_node {
                continue;
            }
            if let Some(k) = self.chain.iter().position(|&c| c == node) {
                match ch.path {
                    ChannelPath::Translation => local[k].translation = ClipAsset::vec3(ch, p),
                    ChannelPath::Rotation => local[k].rotation = ClipAsset::quat(ch, p),
                    ChannelPath::Scale => local[k].scale = ClipAsset::vec3(ch, p),
                    ChannelPath::Weights | ChannelPath::Visibility => {}
                }
            }
        }
        let mut m = Trs::IDENTITY;
        for l in local.iter() {
            m = m.mul(l);
        }
        m
    }

    /// The entity-frame motion from clip time `a` to `b` (no wrap).
    fn delta(
        &self,
        skeleton: &SkeletonAsset,
        clip: &ClipAsset,
        binding: &[u32],
        a: f32,
        b: f32,
    ) -> Trs {
        let pa = self.planar(&self.sample_model(skeleton, clip, binding, a));
        let mut pb = self.planar(&self.sample_model(skeleton, clip, binding, b));
        // Restore travel in recording space before changing to the moving
        // root's frame. Signed spans already account for speed and wrapping.
        let p = clip.placement;
        if self.mode == ROOT_MOTION_PLANAR && clip.in_place() {
            pb.translation += Vec3::new(p.velocity_x, 0., p.velocity_z) * (b - a);
        }
        let r = &self.reference;
        let d = r.to_mat4() * pa.inverse() * pb.to_mat4() * r.inverse();
        let (_, rotation, translation) = d.to_scale_rotation_translation();
        Trs::new(translation, rotation, Vec3::ONE)
    }

    /// Replaces the root's travel in `pose` by the reference's, so the
    /// skeleton stays where the entity is.
    fn pin(&self, pose: &mut [Trs]) {
        let m = self.model_of(pose);
        let p = self.planar(&m);
        let pinned = self.reference.to_mat4() * p.inverse() * m.to_mat4();
        let mut parent = Trs::IDENTITY;
        for &n in &self.chain[..self.chain.len() - 1] {
            parent = parent.mul(&pose[n as usize]);
        }
        let (scale, rotation, translation) =
            (parent.inverse() * pinned).to_scale_rotation_translation();
        pose[self.node as usize] = Trs::new(translation, rotation, scale);
    }
}

/// What a clip's channels move on one skeleton.
#[derive(Clone, Debug, Default)]
pub struct Binding {
    /// The node of each channel ([`crate::bind`]).
    pub nodes: Vec<u32>,
    /// The local rotations of the finger bones, at ease, of the hands the
    /// clip does not move the fingers of.
    pub hands: Vec<(u32, Quat)>,
}

impl Binding {
    /// Makes `out` the pose of `clip` at time `t`. `grip` is how the finger
    /// bones of a hand that holds something are, instead of at ease.
    pub(crate) fn pose(
        &self,
        skeleton: &SkeletonAsset,
        clip: &ClipAsset,
        t: f32,
        mesh: u32,
        grip: &[(u32, Quat)],
        out: &mut Pose,
    ) {
        out.set_rest(skeleton);
        for &(node, ease) in &self.hands {
            let held = grip.iter().find(|g| g.0 == node);
            out.nodes[node as usize].rotation = held.map_or(ease, |g| g.1);
        }
        sample(skeleton, clip, &self.nodes, t, mesh, out);
    }
}

/// One playing clip this tick: where its time went and how much it counts.
pub struct Leaf<'a> {
    pub handle: u64,
    pub clip: &'a ClipAsset,
    pub binding: &'a Binding,
    /// The finger bones of the hands that hold something.
    pub grip: &'a [(u32, Quat)],
    pub t0: f32,
    pub t1: f32,
    /// Times the playback wrapped (signed: negative when playing backwards).
    pub wraps: i32,
    pub weight: f32,
}

/// A marker a leaf passed.
#[derive(Clone, Debug, PartialEq)]
pub struct Fired {
    pub clip: u64,
    pub name: String,
    pub time: f32,
    pub weight: f32,
    /// The graph state that played the leaf (its index in its layer); 0 for a player's.
    pub state: u32,
    /// The graph layer (0 the base); 0 for a player's.
    pub layer: u32,
    /// The leaf weighed most of its layer this tick ([`Dominance`]).
    pub dominant: bool,
}

/// Which leaf of one layer (or of a player) weighs most this tick, and the
/// markers its leaves fired: every leaf is offered in evaluation order,
/// each with its weight; a tie goes to the later one (the state faded to
/// over the one faded from, then the later clip of a blend), a leaf of no
/// weight is never dominant, and [`Dominance::mark`] marks the dominant
/// leaf's markers.
pub struct Dominance {
    /// The first marker of this layer in the tick's list.
    from: usize,
    /// The leaves offered so far.
    leaves: u32,
    /// The heaviest leaf so far, by its order, and its weight.
    best: Option<(u32, f32)>,
    /// Each marker's leaf, from `from` on.
    of: Vec<u32>,
}

impl Dominance {
    /// A layer whose markers start at `from` in the tick's list.
    pub fn new(from: usize) -> Dominance {
        Dominance {
            from,
            leaves: 0,
            best: None,
            of: Vec::new(),
        }
    }

    /// Offers `leaf`, of `weight` in its layer, and adds the markers it
    /// passed to `out`, as played by graph `state` on `layer`.
    pub fn leaf(&mut self, leaf: &Leaf, weight: f32, state: u32, layer: u32, out: &mut Vec<Fired>) {
        let n = self.leaves;
        self.leaves += 1;
        if weight > 0.0 && self.best.is_none_or(|(_, w)| weight >= w) {
            self.best = Some((n, weight));
        }
        let before = out.len();
        leaf.events(out);
        for f in &mut out[before..] {
            f.state = state;
            f.layer = layer;
        }
        self.of.resize(out.len() - self.from, n);
    }

    /// Marks the dominant leaf's markers.
    pub fn mark(self, out: &mut [Fired]) {
        let Some((best, _)) = self.best else {
            return;
        };
        for (f, &n) in out[self.from..].iter_mut().zip(&self.of) {
            f.dominant = n == best;
        }
    }
}

impl Leaf<'_> {
    /// The clip-time spans the playback covered, in order, and repetitions.
    fn spans(&self) -> Vec<(f32, f32, u32)> {
        let len = self.clip.duration;
        let w = self.wraps;
        if w == 0 {
            return vec![(self.t0, self.t1, 1)];
        }
        let (start, end) = if w > 0 { (0., len) } else { (len, 0.) };
        let mut spans = vec![(self.t0, end, 1)];
        if w.unsigned_abs() > 1 {
            spans.push((start, end, w.unsigned_abs() - 1));
        }
        spans.push((start, self.t1, 1));
        spans
    }

    /// Writes the pose at clip time `t` (`t1`, or a stepped player's held
    /// time, [`stepped`]) over the rest pose into `out`, its root's travel
    /// pinned ([`RootMotion`]).
    pub fn pose_into(
        &self,
        skeleton: &SkeletonAsset,
        root: Option<&RootMotion>,
        mesh: u32,
        t: f32,
        out: &mut Pose,
    ) {
        self.binding
            .pose(skeleton, self.clip, t, mesh, self.grip, out);
        // What moves the root of a clip made in place is the body's sway over
        // its feet, not travel: holding it would slide a planted foot.
        if let Some(r) = root.filter(|r| r.mode != ROOT_MOTION_OFF || !self.clip.in_place()) {
            r.pin(&mut out.nodes);
        }
    }

    /// The pose at the clip's first frame (the additive reference).
    pub fn reference(&self, skeleton: &SkeletonAsset, mesh: u32) -> Pose {
        let mut pose = Pose::empty();
        self.binding
            .pose(skeleton, self.clip, 0.0, mesh, &[], &mut pose);
        pose
    }

    /// The root's travel over this tick, in the entity's frame.
    pub fn delta(&self, skeleton: &SkeletonAsset, root: Option<&RootMotion>) -> Trs {
        let Some(r) = root.filter(|r| r.mode != ROOT_MOTION_OFF) else {
            return Trs::IDENTITY;
        };
        let mut d = Trs::IDENTITY;
        for (a, b, mut count) in self.spans() {
            // Each cycle turns the frame of the next stride. Compose rather
            // than scaling its translation, even for reverse playback.
            let mut step = r.delta(skeleton, self.clip, &self.binding.nodes, a, b);
            while count > 0 {
                if count & 1 != 0 {
                    d = d.mul(&step);
                }
                count >>= 1;
                if count > 0 {
                    step = step.mul(&step);
                }
            }
        }
        d
    }

    /// The markers passed this tick: forward spans fire `a <= e < b` (and a
    /// marker at the very end when the span reaches it), backward spans
    /// `b < e <= a` (and one at 0 when the span reaches it).
    pub fn events(&self, out: &mut Vec<Fired>) {
        if self.clip.events.is_empty() || self.weight <= 0.0 {
            return;
        }
        let len = self.clip.duration;
        // Coalesce repeated complete cycles for marker delivery.
        for (a, b, _) in self.spans() {
            for e in &self.clip.events {
                let t = e.time;
                let hit = if a < b {
                    a <= t && (t < b || (t == b && b >= len))
                } else if a > b {
                    b < t && t <= a || (t == b && b <= 0.0)
                } else {
                    false
                };
                if hit {
                    out.push(Fired {
                        clip: self.handle,
                        name: e.name.clone(),
                        time: t,
                        weight: self.weight,
                        state: 0,
                        layer: 0,
                        dominant: false,
                    });
                }
            }
        }
    }
}

/// The clip time a stepped player samples (`AnimationPlayer.stepFps`):
/// `t` floored to whole steps of 1/`fps`, so a pose holds for the step
/// whatever the tick rate; `fps` 0 (or less) is `t`. A non-looping clip
/// that reached its end (`t` at `duration`) shows its last frame.
pub fn stepped(t: f32, fps: f32, duration: f32, looping: bool) -> f32 {
    if fps <= 0.0 || (!looping && t >= duration) {
        return t;
    }
    (t * fps).floor() / fps
}

/// Writes `clip` at time `t` into `pose` (channels the binding leaves
/// unbound are skipped; weight channels count when they target a node that
/// draws mesh `mesh`; visibility channels set the node's flag).
pub fn sample(
    skeleton: &SkeletonAsset,
    clip: &ClipAsset,
    binding: &[u32],
    t: f32,
    mesh: u32,
    pose: &mut Pose,
) {
    let p = clip.frame_pos(t);
    for (ch, &node) in clip.channels.iter().zip(binding) {
        if node == NONE {
            continue;
        }
        let n = &mut pose.nodes[node as usize];
        match ch.path {
            ChannelPath::Translation => n.translation = ClipAsset::vec3(ch, p),
            ChannelPath::Rotation => n.rotation = ClipAsset::quat(ch, p),
            ChannelPath::Scale => n.scale = ClipAsset::vec3(ch, p),
            ChannelPath::Visibility => pose.visible[node as usize] = ClipAsset::visible(ch, p),
            ChannelPath::Weights => {
                if mesh != NONE && skeleton.nodes[node as usize].mesh == mesh {
                    let n = (ch.lanes as usize).min(BLENDSHAPES);
                    ClipAsset::weights(ch, p, &mut pose.weights[..n]);
                }
            }
        }
    }
}
