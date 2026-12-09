//! Sequential pre-resolution of shared animation caches for lock-free parallel
//! evaluation inside `og_lanes::for_each_mut(Site::Anim, ...)`.
//!
//! During `gather` (single-threaded), every clip, channel binding, mirrored
//! clip, layer mask and additive reference pose an entity may read this tick is
//! resolved into [`Prefetched`] as `Arc`s. The parallel `evaluate` phase receives
//! only `&Prefetched` (never `&Shared`), structurally guaranteeing **0 locks**
//! inside `og_lanes`.

use super::*;
use crate::pose::sample;

/// Cached pre-resolved `Arc`s for one `(skeleton, graph, mesh)` pair, built once
/// and shared across all entities and ticks until an asset is invalidated.
#[derive(Default)]
pub(super) struct BoundGraph {
    pub clips: IdMap<u64, Arc<ClipAsset>>,
    pub bindings: IdMap<u64, Arc<Vec<u32>>>,
    pub mirrors: IdMap<u64, std::result::Result<Mirrored, String>>,
    pub masks: Vec<Option<Arc<Vec<f32>>>>,
    pub references: BTreeMap<(u64, bool), Arc<Pose>>,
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
                                let mut pose = Pose::rest(asset);
                                sample(asset, &m.0, &m.1, 0.0, mesh, &mut pose);
                                pose
                            }))
                        })
                    } else {
                        out.clips
                            .get(&clip)
                            .zip(out.bindings.get(&clip))
                            .map(|(c, b)| {
                                sh.reference(skeleton_handle, (clip, false), mesh, || {
                                    let mut pose = Pose::rest(asset);
                                    sample(asset, c, b, 0.0, mesh, &mut pose);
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
        out
    }
}

type PlayerClipEntry = (u64, Option<Arc<ClipAsset>>, Option<Arc<Vec<u32>>>);

/// Pre-resolved `Arc`s for one skeleton entity's tick evaluation (0 heap
/// allocations per entity once the `(skeleton, graph, mesh)` pair is cached).
#[derive(Default)]
pub(super) struct Prefetched {
    graph: Option<Arc<BoundGraph>>,
    player_clips: [PlayerClipEntry; 3],
    player_len: usize,
}

impl Prefetched {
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

    pub(super) fn binding(&self, h: u64) -> Option<&[u32]> {
        for (ch, _, b) in &self.player_clips[..self.player_len] {
            if *ch == h {
                return b.as_deref().map(Vec::as_slice);
            }
        }
        self.graph
            .as_ref()
            .and_then(|bg| bg.bindings.get(&h).map(|b| b.as_slice()))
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
