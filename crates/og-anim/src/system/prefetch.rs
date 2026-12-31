//! Sequential pre-resolution of shared animation caches for lock-free parallel
//! evaluation inside `og_lanes::for_each_mut(Site::Anim, ...)`.
//!
//! During `gather` (single-threaded), every clip, channel binding, mirrored
//! clip, layer mask and additive reference pose an entity may read this tick is
//! resolved into [`Prefetched`] as `Arc`s. The parallel `evaluate` phase receives
//! only `&Prefetched` (never `&Shared`), structurally guaranteeing **0 locks**
//! inside `og_lanes`.

use super::*;

/// Cached pre-resolved `Arc`s for one `(skeleton, graph, mesh)` pair, built once
/// and shared across all entities and ticks until an asset is invalidated.
#[derive(Default)]
pub(super) struct BoundGraph {
    pub clips: IdMap<u64, Arc<ClipAsset>>,
    pub bindings: IdMap<u64, Arc<Binding>>,
    pub mirrors: IdMap<u64, std::result::Result<Mirrored, String>>,
    pub masks: Vec<Option<Arc<Vec<f32>>>>,
    pub references: BTreeMap<(u64, bool), Arc<Pose>>,
    gait_offsets: BTreeMap<(usize, usize), f32>,
    /// The hips and the feet, and by motion where a clip entered by its feet
    /// has them from the hips, frame by frame.
    legs: [u32; 3],
    steps: BTreeMap<usize, (usize, Vec<[Vec3; 2]>)>,
}

/// Where both feet are from the hips.
fn feet_from_hips(skel: &SkeletonAsset, pose: &[Trs], [hips, left, right]: [u32; 3]) -> [Vec3; 2] {
    let model = skel.model_space(pose);
    let from = model[hips as usize].translation;
    [left, right].map(|n| model[n as usize].translation - from)
}

// The first harmonic of relative sole lift locates the left swing even
// across a loop seam. Subtracting the feet cancels vertical root travel.
fn swing_phase(left: &FootPlants, right: &FootPlants) -> Option<f32> {
    use og_core::math::{atan2, sin_cos};
    use std::f32::consts::TAU;
    let count = left.heights.len().saturating_sub(1);
    if count < 4 {
        return None;
    }
    let difference = |i: usize| left.heights[i] - right.heights[i];
    let mean = (0..count).map(difference).sum::<f32>() / count as f32;
    let (mut x, mut y, mut energy) = (0., 0., 0.);
    for i in 0..count {
        let lift = difference(i) - mean;
        let (sin, cos) = sin_cos(TAU * i as f32 / count as f32);
        x += lift * cos;
        y += lift * sin;
        energy += lift * lift;
    }
    // Ignore stationary clips and ones without a dominant cycle: a pure one
    // scores 0.5, captured strides over 0.42. A shuffle whose shoe skims
    // the floor twice a swing scores half that, at an arbitrary phase.
    (energy > 1e-8 && x * x + y * y > 0.375 * count as f32 * energy).then(|| atan2(y, x) / TAU)
}

impl BoundGraph {
    pub(super) fn build(
        sh: &Shared,
        skeleton_handle: u64,
        graph_handle: u64,
        mesh: u32,
        asset: &SkeletonAsset,
        ga: &GraphAsset,
    ) -> Self {
        let mut out = Self::default();
        out.masks.reserve(ga.layers.len());
        let has_additive = ga.layers.iter().any(|l| l.mode == LayerMode::Additive);
        for (li, layer) in ga.layers.iter().enumerate() {
            out.masks
                .push(sh.mask(graph_handle, li, layer, skeleton_handle, asset));
        }
        for node in &ga.nodes {
            if let Motion::Clip { clip, mirror, .. } = node.motion {
                if clip == 0 {
                    continue;
                }
                if !out.clips.contains_key(&clip)
                    && let Some(c) = sh.clips.get(&clip)
                {
                    out.clips.insert(clip, c.clone());
                }
                if !out.bindings.contains_key(&clip)
                    && let Some(b) = sh.binding(skeleton_handle, clip)
                {
                    out.bindings.insert(clip, b);
                }
                if mirror && !out.mirrors.contains_key(&clip) {
                    match sh.mirrored(skeleton_handle, clip) {
                        Ok(Some(m)) => {
                            out.mirrors.insert(clip, Ok(m));
                        }
                        Ok(None) => {}
                        Err(e) => {
                            out.mirrors.insert(clip, Err(e.reason().to_string()));
                        }
                    }
                }
                if has_additive && !out.references.contains_key(&(clip, mirror)) {
                    let ref_pose = if mirror {
                        out.mirrors.get(&clip).and_then(|res| {
                            let m = res.as_ref().ok()?;
                            Some(sh.reference(skeleton_handle, (clip, true), mesh, || {
                                let mut pose = Pose::empty();
                                m.1.pose(asset, &m.0, 0.0, mesh, &[], &mut pose);
                                pose
                            }))
                        })
                    } else {
                        out.clips
                            .get(&clip)
                            .zip(out.bindings.get(&clip))
                            .map(|(c, b)| {
                                sh.reference(skeleton_handle, (clip, false), mesh, || {
                                    let mut pose = Pose::empty();
                                    b.pose(asset, c, 0.0, mesh, &[], &mut pose);
                                    pose
                                })
                            })
                    };
                    if let Some(p) = ref_pose {
                        out.references.insert((clip, mirror), p);
                    }
                }
            }
        }
        for (layer, t) in (ga.layers.iter()).flat_map(|l| l.transitions.iter().map(move |t| (l, t)))
        {
            let motion = layer.states[t.to].motion;
            if !t.match_feet || out.steps.contains_key(&motion) {
                continue;
            }
            // A gait is entered at the step of its slowest moving clip.
            let node = match &ga.nodes[motion].motion {
                Motion::Blend1D { children, .. } => {
                    children.iter().find(|c| c.0 > 0.).map_or(motion, |c| c.1)
                }
                _ => motion,
            };
            let Motion::Clip { clip, mirror, .. } = ga.nodes[node].motion else {
                continue;
            };
            let map = HumanoidMap::detect(asset);
            let (Some(hips), Some(left), Some(right)) = (
                map.node("hips"),
                map.node("leftFoot"),
                map.node("rightFoot"),
            ) else {
                continue;
            };
            let mirrored = out.mirrors.get(&clip).and_then(|m| m.as_ref().ok());
            let (c, b) = match (
                mirror,
                mirrored,
                out.clips.get(&clip),
                out.bindings.get(&clip),
            ) {
                (true, Some(m), ..) => (&m.0, &m.1),
                (false, _, Some(c), Some(b)) => (&**c, &**b),
                _ => continue,
            };
            out.legs = [hips, left, right];
            let mut pose = Pose::empty();
            let steps = (0..c.frames)
                .map(|i| {
                    b.pose(
                        asset,
                        c,
                        (i as f32 / c.rate).min(c.duration),
                        mesh,
                        &[],
                        &mut pose,
                    );
                    feet_from_hips(asset, &pose.nodes, out.legs)
                })
                .collect();
            out.steps.insert(motion, (node, steps));
        }
        for state in ga.layers.iter().flat_map(|l| &l.states).filter(|s| s.gait) {
            let Motion::Blend1D { children, .. } = &ga.nodes[state.motion].motion else {
                continue;
            };
            let mut reference = None;
            for &(speed, node) in children.iter().rev() {
                if speed == 0. {
                    continue;
                }
                let Motion::Clip { clip, mirror, .. } = ga.nodes[node].motion else {
                    continue;
                };
                let detected;
                let map = if let Some(rig) = sh.solved.get(&(skeleton_handle, clip)) {
                    &rig.map
                } else {
                    detected = HumanoidMap::detect(asset);
                    &detected
                };
                let plants = |name| sh.plants(skeleton_handle, (clip, mirror), map.node(name)?);
                if let (Some(left), Some(right)) = (plants("leftFoot"), plants("rightFoot"))
                    && let Some(phase) = swing_phase(&left, &right)
                {
                    let offset = phase - *reference.get_or_insert(phase);
                    out.gait_offsets.insert((state.motion, node), offset);
                }
            }
        }
        out
    }
}

type PlayerClipEntry = (u64, Option<Arc<ClipAsset>>, Option<Arc<Binding>>);

/// Pre-resolved `Arc`s for one skeleton entity's tick evaluation (0 heap
/// allocations per entity once the `(skeleton, graph, mesh)` pair is cached).
#[derive(Default)]
pub(super) struct Prefetched {
    graph: Option<Arc<BoundGraph>>,
    player_clips: [PlayerClipEntry; 3],
    player_len: usize,
    pub grip: Arc<Vec<(u32, Quat)>>,
}

impl Prefetched {
    pub(super) fn gait_offset(&self, motion: usize, node: usize) -> f32 {
        self.graph
            .as_ref()
            .and_then(|g| g.gait_offsets.get(&(motion, node)))
            .copied()
            .unwrap_or_default()
    }

    /// Where in the clip of `motion` the feet stand nearest to those of
    /// `shown`, in cycles.
    pub(super) fn nearest_step(
        &self,
        motion: usize,
        skel: &SkeletonAsset,
        shown: &[Trs],
    ) -> Option<f32> {
        let graph = self.graph.as_ref()?;
        let (node, steps) = graph.steps.get(&motion)?;
        if shown.len() != skel.nodes.len() || steps.len() < 2 {
            return None;
        }
        let now = feet_from_hips(skel, shown, graph.legs);
        let far = |s: &[Vec3; 2]| s[0].distance_squared(now[0]) + s[1].distance_squared(now[1]);
        let (at, _) = (steps.iter().enumerate()).min_by(|a, b| far(a.1).total_cmp(&far(b.1)))?;
        let at = at as f32 / (steps.len() - 1) as f32;
        let offset = self.gait_offset(motion, *node);
        Some(if offset == 0. {
            at
        } else {
            (at - offset).rem_euclid(1.)
        })
    }

    /// Pre-resolves every cache entry `player` and `graph_asset` may need for
    /// `skeleton_handle` / `asset` / `mesh` on this tick.
    pub(super) fn gather(
        sh: &Shared,
        skeleton_handle: u64,
        asset: &SkeletonAsset,
        mesh: u32,
        player: Option<&AnimationPlayer>,
        player_state: &PlayerState,
        graph: Option<(u64, &GraphAsset)>,
    ) -> Self {
        let mut out = Self::default();
        if let Some((graph_handle, ga)) = graph {
            out.graph = Some(sh.bound_graph(skeleton_handle, graph_handle, mesh, asset, ga));
        }
        if let Some(p) = player {
            for clip_h in [p.clip, player_state.clip, player_state.prev_clip] {
                if clip_h == 0 {
                    continue;
                }
                if out
                    .graph
                    .as_ref()
                    .is_some_and(|bg| bg.clips.contains_key(&clip_h))
                {
                    continue;
                }
                if out.player_clips[..out.player_len]
                    .iter()
                    .any(|(h, _, _)| *h == clip_h)
                {
                    continue;
                }
                let clip = sh.clips.get(&clip_h).cloned();
                let binding = sh.binding(skeleton_handle, clip_h);
                out.player_clips[out.player_len] = (clip_h, clip, binding);
                out.player_len += 1;
            }
        }
        out
    }

    pub(super) fn clip(&self, h: u64) -> Option<&ClipAsset> {
        for (ch, c, _) in &self.player_clips[..self.player_len] {
            if *ch == h {
                return c.as_deref();
            }
        }
        self.graph
            .as_ref()
            .and_then(|bg| bg.clips.get(&h).map(Arc::as_ref))
    }

    pub(super) fn binding(&self, h: u64) -> Option<&Binding> {
        for (ch, _, b) in &self.player_clips[..self.player_len] {
            if *ch == h {
                return b.as_deref();
            }
        }
        self.graph
            .as_ref()
            .and_then(|bg| bg.bindings.get(&h).map(Arc::as_ref))
    }

    pub(super) fn mirrored(&self, h: u64) -> Result<Option<&Mirrored>> {
        match self.graph.as_ref().and_then(|bg| bg.mirrors.get(&h)) {
            Some(Ok(m)) => Ok(Some(m)),
            Some(Err(msg)) => Err(invalid(msg.clone())),
            None => Ok(None),
        }
    }

    pub(super) fn mask(&self, layer_idx: usize) -> Option<&[f32]> {
        self.graph
            .as_ref()
            .and_then(|bg| bg.masks.get(layer_idx))
            .and_then(|m| m.as_deref())
            .map(Vec::as_slice)
    }

    pub(super) fn reference(&self, clip: u64, mirror: bool) -> Option<&Pose> {
        self.graph
            .as_ref()
            .and_then(|bg| bg.references.get(&(clip, mirror)).map(Arc::as_ref))
    }
}
