//! A plant grown from numbers: a trunk, up to three levels of branches, a
//! crown that fills its volume, leaves and flowers, so a tree, a shrub or
//! a flower is a handful of parameters and a seed instead of an authored
//! mesh, the same on every host.
//!
//! - [`desc`]: what a plant is grown from, and the one set of limits.
//! - `kinds`: the named kinds' numbers.
//! - `skeleton`: an authored trunk path or skeleton's checks.
//! - `grow`: the limbs (ez-tree's rules, competing for the crown's space
//!   and light) and where leaves and flowers grow.
//! - `crown`: the crown's envelope and the space its limbs compete for.
//! - `wood`: each limb as a tube with a collar, root flare and bark
//!   coordinates.
//! - `leaves`: leaves and flowers as geometry, normals bent to the crown's
//!   dome, shaded by its depth.
//! - `clusters`: leaf-cluster cards and their atlas.
//! - `masses`: the crown as solid masses (a faceted look).
//! - `levels`: the chain of coarser levels.
//! - `textures`: the needle-cluster and bark textures.
//!
//! Besides its meshes a plant returns what og-render's foliage wind reads
//! of each vertex (`foliage.rs` `FoliageVertex`): the pivot its limb sways
//! about (where the limb leaves the trunk) with the limb's stiffness, and
//! for a leaf, a card or a petal the point it is attached at and how much
//! it flutters. A limb and everything growing from it share one pivot and
//! one stiffness, so they bend as one piece and stay joined.

mod clusters;
mod crown;
pub mod desc;
mod grow;
mod kinds;
mod leaves;
mod levels;
mod masses;
mod raster;
mod skeleton;
mod textures;
mod wood;

pub use clusters::{ATLAS_TEXELS, ATLAS_TILE, ATLAS_TILES};
pub use desc::*;
pub use kinds::{Kind, PlantLook};
pub use textures::{BARK_TEXELS, TUFT_TEXELS, bark_texture, tuft_texture};
pub use wood::BARK_TILE;

use crate::generators::Mesh;
use grow::Sway;

use glam::DVec3;

/// What a level's leaves mesh holds, so the cook gives it its material.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LeafKind {
    /// The plant's own leaves and flowers, in vertex colours (a tuft's
    /// cards read [`tuft_texture`]).
    #[default]
    Leaves,
    /// Leaf-cluster cards reading the model's atlas
    /// ([`PlantModel::atlas`]), tinted by their vertex colours; cut out at
    /// half coverage.
    Cards,
    /// Solid masses, one flat colour a face: no leaf's light passes them.
    Masses,
}

/// A grown level: its wood and what grows on it, each with a vertex's
/// wind attributes beside it (`[pivot x y z, stiffness, anchor x y z,
/// flutter]`). The wood's vertex colours are the crown's shade on it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PlantMesh {
    pub wood: Mesh,
    pub wood_wind: Vec<[f32; 8]>,
    pub leaves: Mesh,
    pub leaf_wind: Vec<[f32; 8]>,
    pub leaf_kind: LeafKind,
    pub branches: usize,
    pub leaf_count: usize,
    pub flower_count: usize,
}

impl PlantMesh {
    fn take_leaves(&mut self, other: PlantMesh) {
        self.leaves = other.leaves;
        self.leaf_wind = other.leaf_wind;
        self.leaf_kind = other.leaf_kind;
        self.leaf_count = other.leaf_count;
        self.flower_count = other.flower_count;
    }
}

/// What the crown is, for whatever stands in for it from afar (a cover's
/// mean colour, a far canopy): its box about its centre, where its foot
/// and top are, the mean colour of its leaves and their one-sided area.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CrownStats {
    pub centre: DVec3,
    pub half_extent: DVec3,
    pub base: f64,
    pub top: f64,
    /// Linear, shade included.
    pub albedo: [f32; 3],
    pub leaf_area: f64,
}

/// A grown plant: its full level, its coarser ones (finest first), the
/// cards' atlas when they have one ([`ATLAS_TEXELS`]² RGBA8 rows from the
/// top, sRGB colour and straight coverage) and its crown.
#[derive(Clone, Debug, PartialEq)]
pub struct PlantModel {
    pub full: PlantMesh,
    pub levels: Vec<PlantMesh>,
    pub atlas: Option<Vec<u8>>,
    pub crown: Option<CrownStats>,
}

/// Grows `p`. `detail` (0..1, 1 as written) draws its wood with fewer
/// sections and sides.
pub fn plant(p: &Plant, detail: f64) -> Result<PlantModel, String> {
    p.check()?;
    let topo = skeleton::check(p)?;
    let sk = grow::grow(p, &topo)?;
    let detail = if detail.is_finite() {
        detail.clamp(1.0 / 64.0, 1.0)
    } else {
        1.0
    };
    let stride = (1.0 / detail).round().max(1.0) as usize;
    let mut grown = PlantMesh::default();
    let spans = leaves::grow_leaves(&mut grown, p, &sk);
    let deepest = sk.limbs.iter().map(|l| l.level).max().unwrap_or(0);
    let mut full = match p.canopy {
        Canopy::Leaves => levels::wood_of(&sk, |_| true, stride, detail),
        Canopy::Masses => levels::wood_of(&sk, |l| l + 1 < deepest.max(2), stride, detail),
    };
    match p.canopy {
        Canopy::Leaves => full.take_leaves(grown.clone()),
        Canopy::Masses => {
            let count = (sk.leaves.len() / 300).clamp(3, 20);
            full.take_leaves(masses::masses(&sk, &spans, &grown.leaves, count, 40));
        }
    }
    let (levels, atlas) = levels::chain(p, &sk, &full, &grown.leaves, &spans);
    let crown = sk.envelope.map(|env| {
        let [lo, hi] = env.bounds();
        let (mut sum, mut n, mut area) = ([0.0f64; 3], 0usize, 0.0f64);
        for c in &grown.leaves.colors {
            for k in 0..3 {
                sum[k] += f64::from(c[k]);
            }
            n += 1;
        }
        let at = |i: u32| DVec3::from(grown.leaves.positions[i as usize].map(f64::from));
        for t in grown.leaves.indices.as_chunks::<3>().0 {
            area += 0.5 * (at(t[1]) - at(t[0])).cross(at(t[2]) - at(t[0])).length();
        }
        CrownStats {
            centre: 0.5 * (lo + hi),
            half_extent: 0.5 * (hi - lo),
            base: lo.y,
            top: hi.y,
            albedo: sum.map(|s| (s / n.max(1) as f64) as f32),
            leaf_area: area,
        }
    });
    Ok(PlantModel {
        full,
        levels,
        atlas,
        crown,
    })
}

fn wind_of(sway: Sway, anchor: DVec3, flutter: f32) -> [f32; 8] {
    let (p, a) = (sway.pivot.as_vec3(), anchor.as_vec3());
    [p.x, p.y, p.z, sway.stiffness as f32, a.x, a.y, a.z, flutter]
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Ways this could fail: a seed grows another plant on another run (a
    /// map's order, libm), two seeds grow the same one, or the colours'
    /// and flowers' draws move the wood.
    #[test]
    fn a_seed_names_one_plant_and_colours_and_flowers_leave_its_shape_alone() {
        let p = Plant::default();
        let a = plant(&p, 1.0).unwrap();
        assert_eq!(a, plant(&p, 1.0).unwrap());
        let other = plant(
            &Plant {
                seed: 2,
                ..p.clone()
            },
            1.0,
        )
        .unwrap();
        assert_ne!(a.full.wood.positions, other.full.wood.positions);
        let mut flowered = p;
        flowered.flowers = Some(Flowers::default());
        flowered.leaves = Some(Leaves {
            color: [1.0, 0.0, 0.0],
            ..Leaves::default()
        });
        let f = plant(&flowered, 1.0).unwrap();
        assert_eq!(a.full.wood, f.full.wood);
        assert_eq!(
            a.full.leaves.positions[..],
            f.full.leaves.positions[..a.full.leaves.positions.len()]
        );
        assert!(f.full.flower_count > 0 && a.full.flower_count == 0);
    }
}

#[cfg(test)]
mod dev_stats {
    use super::*;
    #[test]
    fn dev_stats() {
        for k in [
            Kind::Oak,
            Kind::Pine,
            Kind::Birch,
            Kind::Willow,
            Kind::Shrub,
            Kind::Palm,
            Kind::Fern,
        ] {
            let (mut p, _) = k.plant();
            for canopy in [Canopy::Leaves, Canopy::Masses] {
                p.canopy = canopy;
                let t = std::time::Instant::now();
                let m = plant(&p, 1.0).unwrap();
                let tris = |l: &PlantMesh| (l.wood.triangle_count(), l.leaves.triangle_count());
                println!(
                    "{k:?} {canopy:?}: full {:?} leaves {} levels {:?} atlas {} crown {:?} {:?}",
                    tris(&m.full),
                    m.full.leaf_count,
                    m.levels.iter().map(tris).collect::<Vec<_>>(),
                    m.atlas.is_some(),
                    m.crown.map(|c| (c.half_extent, c.top, c.albedo)),
                    t.elapsed()
                );
            }
        }
    }
}
