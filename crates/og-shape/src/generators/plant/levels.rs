//! A plant's levels of detail, finest first, each kept only when it draws
//! fewer triangles than the one before:
//!
//! - a realistic crown ([`Canopy::Leaves`]): every leaf; then, of
//!   botanical ones, every leaf on fewer cells ([`Detail::Bent`]), and of a
//!   conifer's shoots, a few wide needles ([`Detail::Sparse`]); then near
//!   leaf-cluster cards on all the wood at half its sections and sides;
//!   then far cards on the trunk and its limbs alone, at a quarter. The
//!   cook bakes the impostor past them.
//! - in a style ([`og_core::form::Form`]): the near cards from the start, on
//!   all the wood but its last twigs; then the far ones.
//! - in a style past [`super::desc::MASSED`]: round masses from the start, on
//!   the trunk and its limbs; then coarser ones.
//! - a faceted crown ([`Canopy::Masses`]): masses of up to 40 hull points
//!   on the wood to its first level of limbs; then masses of up to 14 on
//!   the trunk and its limbs at half their sides.

use super::PlantMesh;
use super::clusters::{Cards, cards};
use super::desc::{Bark, Canopy, Growth, LeafShape, Plant};
use super::grow::{Limb, Skeleton};
use super::leaves::{Detail, FoliageSpans, Span, grow_leaves};
use super::lobes;
use super::masses::masses;
use super::wood::{Wrap, wood};
use crate::generators::Mesh;

/// The cards' atlas, and where the leaves' own texture lies in it (u0,
/// v0, u1, v1).
pub(super) struct Atlas {
    pub rgba: Vec<u8>,
    pub own: [f32; 4],
}

/// The wood of the limbs `keep` takes, every `stride`th section at
/// `detail` of its sides.
pub(super) fn wood_of(
    sk: &Skeleton,
    bark: &Bark,
    keep: impl Fn(&Limb) -> bool,
    stride: usize,
    detail: f64,
) -> PlantMesh {
    let mut out = PlantMesh::default();
    let wrap = Wrap::new(bark, sk);
    for limb in sk.limbs.iter().filter(|l| keep(l)) {
        let parent = limb.parent.map(|(p, _)| &sk.limbs[p]);
        wood(&mut out, limb, parent, stride, detail, &wrap);
    }
    out.branches = sk.limbs.iter().filter(|l| keep(l)).count();
    out
}

/// The two levels of a style's round masses: the far one of fewer, larger
/// leaves on coarser lobes and wood.
pub(super) fn massed(p: &Plant, sk: &Skeleton, leaves: &[Span], detail: f64) -> [PlantMesh; 2] {
    let made = lobes::gathered(p, sk, leaves);
    let limbs = lobes::limbs(p, sk, &made);
    let wrap = Wrap::new(&p.bark, sk);
    let level = |stride: usize, detail: f64, finish| {
        let mut out = PlantMesh::default();
        for limb in limbs.iter().filter(|l| !l.sections.is_empty()) {
            let parent = limb.parent.map(|(p, _)| &sk.limbs[p]);
            wood(&mut out, limb, parent, stride, detail, &wrap);
            out.branches += 1;
        }
        out.take_leaves(lobes::lobes(p, sk, leaves, &made, finish));
        out
    };
    let mut far = level(4, 0.35, lobes::FAR);
    far.error = sk.envelope.map_or(0.1, |e| 0.012 * e.height());
    [level(2, 0.75 * detail, lobes::NEAR), far]
}

/// The coarser levels and, for cards, their atlas and where the leaves'
/// own texture lies in it (see the module's doc).
/// `full` is the full level; `leaves` every leaf as grown, each one's
/// place in it `spans`. `drawn`: a style's cards, whose near ones `full`
/// already is.
pub(super) fn chain(
    p: &Plant,
    sk: &Skeleton,
    full: &PlantMesh,
    leaves: &Mesh,
    spans: &FoliageSpans,
    drawn: Option<Cards>,
) -> (Vec<PlantMesh>, Option<Atlas>) {
    let deepest = sk.limbs.iter().map(|l| l.level).max().unwrap_or(0);
    let tris = |m: &PlantMesh| m.wood.triangle_count() + m.leaves.triangle_count();
    let mut levels = Vec::new();
    let mut atlas = None;
    if let Some(c) = drawn {
        let mut far = wood_of(sk, &p.bark, |l| l.level < deepest.clamp(1, 2), 4, 0.35);
        far.take_leaves(c.far);
        far.error = (0.045 * c.bough).clamp(0.045, 0.13);
        let atlas = Atlas {
            rgba: c.atlas,
            own: c.own,
        };
        return (vec![far], Some(atlas));
    }
    match p.canopy {
        Canopy::Leaves => {
            if let Some(c) = cards(sk, spans, leaves, p) {
                // Calibrate near and far card errors to stay strictly ordered
                // below the impostor switch so crossed cluster cards actually
                // bridge full geometry to the octahedral card.
                let leaf = p.leaves.map_or(0.2, |l| l.size * l.width.min(1.0));
                // Its last twigs are about a pixel wide where it takes over:
                // cards alone would turn a twiggy crown plain green there.
                let mut near = wood_of(sk, &p.bark, |_| true, 2, 0.5);
                near.take_leaves(c.near);
                near.error = (0.32 * leaf).clamp(0.022, 0.072);
                // Each terminal frond is already in the cards. Do not
                // bring its entire woody skeleton back at the far level, but
                // for a leader on the stem itself: without its wood a
                // conifer's top floats over it.
                let leads = |l: &Limb| {
                    p.growth == Growth::Evergreen
                        && l.level > 1
                        && l.parent.is_some_and(|(p, _)| sk.limbs[p].level == 0)
                };
                let limbs = |l: &Limb| l.level < deepest.max(1) || leads(l);
                let mut far = wood_of(sk, &p.bark, limbs, 4, 0.25);
                far.take_leaves(c.far);
                // A far card flattens a whole bough, however small its
                // leaves are.
                far.error = (0.75 * leaf).max(0.045 * c.bough).clamp(0.045, 0.13);
                levels.extend([near, far]);
                atlas = Some(Atlas {
                    rgba: c.atlas,
                    own: c.own,
                });
            } else if deepest == 0
                && !spans.flowers.is_empty()
                && p.flower_mesh.is_none()
                && p.leaf_mesh.is_none()
                && p.leaves.is_none_or(|l| l.shape == LeafShape::Blade)
            {
                let mut spray = wood_of(sk, &p.bark, |_| true, 4, 0.25);
                grow_leaves(&mut spray, p, sk, Detail::Outline);
                spray.error = p
                    .leaves
                    .map_or(0., |l| l.size * l.width)
                    .max(p.flowers.map_or(0., |f| f.size * f.width));
                levels.push(spray);
            } else {
                let mut bare = wood_of(sk, &p.bark, |_| true, 2, 0.5);
                bare.error = sk.limbs.iter().map(|l| l.base_radius).fold(0.0, f64::max) * 0.1;
                if p.leaves.is_none() {
                    // Its flowers are all it bears: it keeps them.
                    bare.take_leaves(full.clone());
                }
                levels.push(bare);
            }
        }
        Canopy::Masses => {
            let mut coarse = wood_of(sk, &p.bark, |l| l.level <= 1, 2, 0.5);
            let count = (sk.leaves.len() / 600).clamp(2, 10);
            coarse.take_leaves(masses(sk, &spans.leaves, leaves, count, 14));
            coarse.error = sk.envelope.map_or(0.5, |e| 0.04 * e.height());
            levels.push(coarse);
        }
    }
    if p.botanical {
        let mut grown = PlantMesh::default();
        grow_leaves(&mut grown, p, sk, Detail::Bent);
        if levels.first().is_none_or(|l| grown.error < l.error) {
            let mut bent = PlantMesh {
                wood: full.wood.clone(),
                wood_wind: full.wood_wind.clone(),
                branches: full.branches,
                error: grown.error,
                ..PlantMesh::default()
            };
            bent.take_leaves(grown);
            levels.insert(0, bent);
        }
    }
    let shoot = (p.leaves).filter(|l| l.shape == LeafShape::Shoot && !p.botanical);
    // Needles all round a twig show from where its sprigs close up; those of a
    // flat spray half as well.
    let round = shoot.is_some_and(|l| l.rows != 2) && p.leaf_mesh.is_none();
    if shoot.is_some() && p.leaf_mesh.is_none() {
        let sparse = |one_of: u32| {
            // On all its sides: a trunk with half of them stands as far
            // off as the cards do.
            let stride = if one_of == 4 { 2 } else { 1 };
            let mut level = wood_of(sk, &p.bark, |_| true, stride, 1.0);
            let mut grown = PlantMesh::default();
            grow_leaves(&mut grown, p, sk, Detail::Sparse(one_of));
            level.error = grown.error;
            level.take_leaves(grown);
            level
        };
        for level in [sparse(4), sparse(if round { 1 } else { 2 })] {
            if levels.first().is_none_or(|l| level.error < l.error) {
                levels.insert(0, level);
            }
        }
    }
    let mut drawn = tris(full);
    let leafy = !full.leaves.indices.is_empty();
    let kept = levels
        .into_iter()
        .enumerate()
        .filter(|(i, l)| {
            // (A small shoot's needles are a few more to draw than its sprigs.)
            let keep =
                (tris(l) < drawn || round && *i == 0) && (!leafy || !l.leaves.indices.is_empty());
            if keep {
                drawn = tris(l);
            }
            keep
        })
        .map(|(_, l)| l)
        .collect();
    (kept, atlas)
}
