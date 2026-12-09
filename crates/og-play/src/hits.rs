//! Hit volumes against hurt volumes and colliders: each active hit volume
//! is swept from where it was at the last tick to where it is, so a fast
//! blade meets what it passed through between two ticks, and each target
//! is reported once a swing.
//!
//! Broad-phase: Sweep-and-Prune on the X axis over hurt-volume AABBs prunes
//! narrow-phase swept sub-step checks from `O(V * S * H)` to
//! `O((V + H) log H + V * k * S)`.

use crate::contact::{Contact, touch};
use crate::shape::{Motion, Pose, Shape, Solid};
use og_core::glam::Vec3;
use std::collections::BTreeMap;

/// The most tests a sweep makes in one tick: past it, a volume moving
/// farther than this many of its thickness in a tick may step over a
/// target thinner than the gap.
pub const MAX_STEPS: u32 = 64;

/// A hit volume as the tick leaves it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Volume {
    pub entity: u64,
    /// Whose swing it is: what a target is reported once to.
    pub owner: u64,
    pub team: u32,
    pub swing: u32,
    pub active: bool,
    /// When `true` (default), an `active: false -> true` edge automatically
    /// advances the internal swing generation so targets can be struck again
    /// even if callers do not manually increment `swing`.
    pub auto_swing: bool,
    pub shape: Shape,
    /// Where it was at the last tick, when it was active then too: the
    /// sweep starts there. `None` tests where it is now alone.
    pub from: Option<Pose>,
    pub to: Pose,
    /// The collider layers it hits besides hurt volumes; 0 hits none.
    pub colliders: u32,
}

/// A hurt volume, placed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hurt {
    pub entity: u64,
    /// Who is hurt: what a hit names as its target.
    pub owner: u64,
    pub team: u32,
    pub solid: Solid,
}

/// The colliders a hit volume may strike, as the physics world answers.
pub trait Colliders {
    /// The colliders on `layers` that overlap `shape` at `pose`, each with
    /// where they meet, in collider entity order; never `exclude`.
    fn overlap(&self, shape: &Shape, pose: &Pose, layers: u32, exclude: u64)
    -> Vec<(u64, Contact)>;
}

/// No colliders: hurt volumes only.
pub struct NoColliders;

impl Colliders for NoColliders {
    fn overlap(&self, _: &Shape, _: &Pose, _: u32, _: u64) -> Vec<(u64, Contact)> {
        Vec::new()
    }
}

/// A target struck for the first time in a swing.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hit {
    pub volume: u64,
    pub owner: u64,
    pub swing: u32,
    /// The hurt volume's owner, or the collider's entity.
    pub target: u64,
    /// The hurt volume struck first; 0 for a collider.
    pub hurt: u64,
    pub point: Vec3,
    pub normal: Vec3,
}

/// How many tests a sweep from `from` to `to` makes: enough that no point
/// of the shape moves farther than its thickness between two.
pub fn steps(shape: &Shape, motion: &Motion) -> u32 {
    let thickness = shape.thickness();
    if thickness <= 0.0 {
        return 1;
    }
    let n = (shape.travel(motion) / thickness).ceil();
    if n.is_nan() || n < 1.0 {
        1
    } else if n > MAX_STEPS as f32 {
        MAX_STEPS
    } else {
        n as u32
    }
}

/// The poses a volume is tested at this tick, in order.
fn poses(v: &Volume) -> Vec<Pose> {
    match v.from {
        None => vec![v.to],
        Some(from) => {
            let motion = Motion::between(from, v.to);
            let n = steps(&v.shape, &motion);
            (1..=n).map(|i| motion.at(i as f32 / n as f32)).collect()
        }
    }
}

#[derive(Clone, Copy)]
struct HurtBounds {
    min: Vec3,
    max: Vec3,
    idx: usize,
}

const SWINGS_MAGIC: [u8; 4] = *b"OGPL";

/// The targets each owner's swing has struck, plus `auto_swing` edge tracking:
/// world state, saved and hashed with the world.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Swings {
    struck: BTreeMap<(u64, u32), Vec<u64>>,
    /// Per hit-volume entity: `(was_active, auto_gen)` for false->true auto_swing edges.
    auto_state: BTreeMap<u64, (bool, u32)>,
}

impl Swings {
    /// One tick: every active volume swept, in the order given (the
    /// binding's entity order), against every hurt volume of another team
    /// and owner (pruned via X-axis Sweep-and-Prune AABB broad-phase) and
    /// the colliders on its layers. Returns each target struck for the first
    /// time in its swing, at the earliest test that met it (ties: the first
    /// hurt volume given), by volume, then test, then target.
    pub fn step(
        &mut self,
        volumes: &[Volume],
        hurts: &[Hurt],
        colliders: &dyn Colliders,
    ) -> Vec<Hit> {
        // Update `auto_swing` false->true edges for all present volumes first.
        let mut eff_swings: Vec<(u64, u32)> = Vec::with_capacity(volumes.len());
        for v in volumes {
            let entry = self.auto_state.entry(v.entity).or_insert((false, u32::MAX));
            let use_auto = v.auto_swing && v.swing == 0;
            if use_auto && v.active && !entry.0 {
                entry.1 = entry.1.wrapping_add(1);
            }
            entry.0 = v.active;
            let eff = if use_auto { entry.1 } else { v.swing };
            eff_swings.push((v.owner, eff));
        }

        let mut out = Vec::new();
        let any_active = volumes.iter().any(|v| v.active);
        if any_active {
            // Sweep-and-Prune X-axis sorted AABB index over all hurt volumes.
            let mut sorted_hurts: Vec<HurtBounds> = hurts
                .iter()
                .enumerate()
                .map(|(idx, h)| {
                    let (min, max) = h.solid.aabb();
                    HurtBounds { min, max, idx }
                })
                .collect();
            sorted_hurts.sort_unstable_by(|a, b| {
                a.min.x.total_cmp(&b.min.x).then_with(|| a.idx.cmp(&b.idx))
            });

            let mut candidate_indices: Vec<usize> = Vec::new();
            for (vi, v) in volumes.iter().enumerate() {
                if !v.active {
                    continue;
                }
                let (_, eff_swing) = eff_swings[vi];
                let step_poses = poses(v);
                let mut step_solids = Vec::with_capacity(step_poses.len());
                let mut env_min = Vec3::splat(f32::MAX);
                let mut env_max = Vec3::splat(f32::MIN);
                for pose in &step_poses {
                    let solid = v.shape.place(pose);
                    let (smin, smax) = solid.aabb();
                    env_min = env_min.min(smin);
                    env_max = env_max.max(smax);
                    step_solids.push(solid);
                }

                // Broad-phase: binary search upper bound on X, filter by 3D AABB + team/owner.
                candidate_indices.clear();
                let upper = sorted_hurts.partition_point(|hb| hb.min.x <= env_max.x);
                for hb in &sorted_hurts[..upper] {
                    if hb.max.x < env_min.x
                        || hb.min.y > env_max.y
                        || hb.max.y < env_min.y
                        || hb.min.z > env_max.z
                        || hb.max.z < env_min.z
                    {
                        continue;
                    }
                    let h = &hurts[hb.idx];
                    if h.team == v.team || h.owner == v.owner {
                        continue;
                    }
                    candidate_indices.push(hb.idx);
                }
                // Restore original hurt volume order so tie-breaking is 100% identical.
                candidate_indices.sort_unstable();

                // Per target: the earliest test, the hurt volume and where.
                let mut met: BTreeMap<u64, (usize, u64, Contact)> = BTreeMap::new();
                for (i, (pose, solid)) in step_poses.iter().zip(&step_solids).enumerate() {
                    for &hi in &candidate_indices {
                        let h = &hurts[hi];
                        if met.contains_key(&h.owner) {
                            continue;
                        }
                        if let Some(c) = touch(solid, &h.solid) {
                            met.insert(h.owner, (i, h.entity, c));
                        }
                    }
                    if v.colliders != 0 {
                        for (e, c) in colliders.overlap(&v.shape, pose, v.colliders, v.owner) {
                            if e != v.entity && e != v.owner {
                                met.entry(e).or_insert((i, 0, c));
                            }
                        }
                    }
                }
                let mut found: Vec<(usize, u64, u64, Contact)> =
                    met.into_iter().map(|(t, (i, h, c))| (i, t, h, c)).collect();
                found.sort_by_key(|&(i, t, ..)| (i, t));
                let struck = self.struck.entry((v.owner, eff_swing)).or_default();
                for (_, target, hurt, c) in found {
                    if let Err(at) = struck.binary_search(&target) {
                        struck.insert(at, target);
                        out.push(Hit {
                            volume: v.entity,
                            owner: v.owner,
                            swing: eff_swing,
                            target,
                            hurt,
                            point: c.point,
                            normal: c.normal,
                        });
                    }
                }
            }
        }
        self.struck
            .retain(|&(owner, swing), _| eff_swings.contains(&(owner, swing)));
        self.auto_state
            .retain(|&entity, _| volumes.iter().any(|v| v.entity == entity));
        out
    }

    /// The targets `owner`'s swing `swing` has struck, in entity order.
    pub fn struck(&self, owner: u64, swing: u32) -> &[u64] {
        self.struck
            .get(&(owner, swing))
            .map_or(&[], |t| t.as_slice())
    }

    /// Iterates all active `(owner, swing, targets)` entries for inspection.
    pub fn iter_struck(&self) -> impl Iterator<Item = (u64, u32, &[u64])> {
        self.struck
            .iter()
            .map(|(&(o, s), targets)| (o, s, targets.as_slice()))
    }

    /// As bytes, for the world's state block: little-endian, in key order.
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut out = Vec::new();
        out.extend_from_slice(&SWINGS_MAGIC);
        out.extend((self.struck.len() as u32).to_le_bytes());
        for (&(owner, swing), targets) in &self.struck {
            out.extend(owner.to_le_bytes());
            out.extend(swing.to_le_bytes());
            out.extend((targets.len() as u32).to_le_bytes());
            for t in targets {
                out.extend(t.to_le_bytes());
            }
        }
        out.extend((self.auto_state.len() as u32).to_le_bytes());
        for (&entity, &(was_active, swing_gen)) in &self.auto_state {
            out.extend(entity.to_le_bytes());
            out.push(u8::from(was_active));
            out.extend(swing_gen.to_le_bytes());
        }
        out
    }

    /// From [`Swings::to_bytes`]; `None` for bytes it did not write.
    pub fn from_bytes(bytes: &[u8]) -> Option<Swings> {
        let mut at = 0usize;
        let mut take = |n: usize| -> Option<&[u8]> {
            let s = bytes.get(at..at + n)?;
            at += n;
            Some(s)
        };
        if take(4)? != SWINGS_MAGIC {
            return None;
        }
        let u32_ = |s: &[u8]| u32::from_le_bytes(s.try_into().expect("four bytes"));
        let u64_ = |s: &[u8]| u64::from_le_bytes(s.try_into().expect("eight bytes"));
        let mut struck = BTreeMap::new();
        for _ in 0..u32_(take(4)?) {
            let owner = u64_(take(8)?);
            let swing = u32_(take(4)?);
            let n = u32_(take(4)?) as usize;
            let mut targets = Vec::with_capacity(n.min(1024));
            for _ in 0..n {
                targets.push(u64_(take(8)?));
            }
            struck.insert((owner, swing), targets);
        }
        let mut auto_state = BTreeMap::new();
        for _ in 0..u32_(take(4)?) {
            let entity = u64_(take(8)?);
            let was_active = take(1)?[0] != 0;
            let swing_gen = u32_(take(4)?);
            auto_state.insert(entity, (was_active, swing_gen));
        }
        (at == bytes.len()).then_some(Swings { struck, auto_state })
    }
}
