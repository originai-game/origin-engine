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

/// Pre-resolved `Arc`s for one skeleton entity's tick evaluation.
#[derive(Default)]
pub(super) struct Prefetched {
    pub clips: IdMap<u64, Arc<ClipAsset>>,
    pub bindings: IdMap<u64, Arc<Vec<u32>>>,
    pub mirrors: IdMap<u64, std::result::Result<Mirrored, String>>,
    pub masks: Vec<Option<Arc<Vec<f32>>>>,
    pub references: BTreeMap<(u64, bool), Arc<Pose>>,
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
        let mut add_clip = |clip_h: u64, mirror: bool, need_ref: bool| {
            if clip_h == 0 {
                return;
            }
            if !out.clips.contains_key(&clip_h)
                && let Some(c) = sh.clips.get(&clip_h)
            {
                out.clips.insert(clip_h, c.clone());
            }
            if !out.bindings.contains_key(&clip_h)
                && let Some(b) = sh.binding(skeleton_handle, clip_h)
            {
                out.bindings.insert(clip_h, b);
            }
            if mirror && !out.mirrors.contains_key(&clip_h) {
                match sh.mirrored(skeleton_handle, clip_h) {
                    Ok(Some(m)) => {
                        out.mirrors.insert(clip_h, Ok(m));
                    }
                    Ok(None) => {}
                    Err(e) => {
                        out.mirrors.insert(clip_h, Err(e.reason().to_string()));
                    }
                }
            }
            if need_ref && !out.references.contains_key(&(clip_h, mirror)) {
                let ref_pose = if mirror {
                    out.mirrors.get(&clip_h).and_then(|res| {
                        let m = res.as_ref().ok()?;
                        Some(sh.reference(skeleton_handle, (clip_h, true), mesh, || {
                            let mut pose = Pose::rest(asset);
                            sample(asset, &m.0, &m.1, 0.0, mesh, &mut pose);
                            pose
                        }))
                    })
                } else {
                    out.clips
                        .get(&clip_h)
                        .zip(out.bindings.get(&clip_h))
                        .map(|(c, b)| {
                            sh.reference(skeleton_handle, (clip_h, false), mesh, || {
                                let mut pose = Pose::rest(asset);
                                sample(asset, c, b, 0.0, mesh, &mut pose);
                                pose
                            })
                        })
                };
                if let Some(p) = ref_pose {
                    out.references.insert((clip_h, mirror), p);
                }
            }
        };

        if let Some(p) = player {
            add_clip(p.clip, false, false);
            add_clip(player_state.clip, false, false);
            add_clip(player_state.prev_clip, false, false);
        }

        if let Some((graph_handle, ga)) = graph {
            out.masks.reserve(ga.layers.len());
            let has_additive = ga.layers.iter().any(|l| l.mode == LayerMode::Additive);
            for (li, layer) in ga.layers.iter().enumerate() {
                out.masks
                    .push(sh.mask(graph_handle, li, layer, skeleton_handle, asset));
            }
            for node in &ga.nodes {
                if let Motion::Clip { clip, mirror, .. } = node.motion {
                    add_clip(clip, mirror, has_additive);
                }
            }
        }
        out
    }

    pub(super) fn clip(&self, h: u64) -> Option<&ClipAsset> {
        self.clips.get(&h).map(Arc::as_ref)
    }

    pub(super) fn binding(&self, h: u64) -> Option<&[u32]> {
        self.bindings.get(&h).map(|b| b.as_slice())
    }

    pub(super) fn mirrored(&self, h: u64) -> Result<Option<&Mirrored>> {
        match self.mirrors.get(&h) {
            Some(Ok(m)) => Ok(Some(m)),
            Some(Err(msg)) => Err(invalid(msg.clone())),
            None => Ok(None),
        }
    }

    pub(super) fn mask(&self, layer_idx: usize) -> Option<&[f32]> {
        self.masks
            .get(layer_idx)
            .and_then(|m| m.as_deref())
            .map(Vec::as_slice)
    }

    pub(super) fn reference(&self, clip: u64, mirror: bool) -> Option<&Pose> {
        self.references.get(&(clip, mirror)).map(Arc::as_ref)
    }
}
