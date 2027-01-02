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
//! - `individuals`: the unlike plants one description grows.
//! - `crown`: the crown's envelope and the space its limbs compete for.
//! - `wood`: each limb as a tube with a collar, root flare and bark
//!   coordinates.
//! - `leaves`: leaves and flowers as geometry, normals bent to the crown's
//!   dome, shaded by its depth.
//! - `clusters`: leaf-cluster cards and their atlas.
//! - `masses`: the crown as solid masses (a faceted look).
//! - `lobes`: the crown as round masses shingled with leaves (a plain style).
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
mod herbs;
mod individuals;
mod kinds;
mod leaves;
mod levels;
mod lobes;
mod masses;
mod outline;
mod raster;
mod ribs;
mod skeleton;
mod textures;
mod wood;

pub use clusters::{ATLAS_TEXELS, ATLAS_TILE, ATLAS_TILES};
pub use desc::*;
pub use herbs::{Herbs, herb_cards};
pub use individuals::{Individual, individual};
pub use kinds::{Kind, PlantLook};
pub use outline::leaf_margin;
pub use textures::{bark_texture, botanical_maps, leaf_finish, leaf_texture};
pub use wood::{BARK_TILE, moss_tint};

use crate::generators::Mesh;
use grow::Sway;

use glam::DVec3;

/// What a level's leaves mesh holds, so the cook gives it its material.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LeafKind {
    /// The plant's own leaves and flowers, in vertex colours (a tuft's
    /// cards and broad leaves are cut by [`leaf_texture`]).
    #[default]
    Leaves,
    /// Leaf-cluster cards reading the model's atlas
    /// ([`PlantModel::atlas`]), tinted by their vertex colours; cut out at
    /// half coverage. With an atlas the full level's leaves read it too
    /// (its own tile), so one material draws both.
    Cards,
    /// Solid masses: faceted, one flat colour a face, or a style's round ones
    /// shingled with leaves.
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
    /// How far, in metres, its drawing differs from the full level's (0
    /// for the full level): the width of the twigs it drops, the size of
    /// the leaves its cards stand for. A level is drawn while this covers
    /// less than a pixel or so.
    pub error: f64,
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
/// and top are, and the mean colour of its leaves.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CrownStats {
    pub centre: DVec3,
    pub half_extent: DVec3,
    pub base: f64,
    pub top: f64,
    /// Linear, without baked crown shading.
    pub albedo: [f32; 3],
    /// One side of all the leaves it grew (m²), whatever `detail` or
    /// coarser level draws them. 0 for a bare crown.
    pub leaf_area: f64,
    /// The ground (m²) inside the leaves' real outline seen straight from
    /// above, its bays left out: not the box's ellipse. `leaf_area` over
    /// it is the leaf area index. 0 for a bare crown.
    pub ground_area: f64,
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
    /// Its crown of flowers, where it has days of its own for them
    /// ([`Flowers::bloom`]): drawn over the same wood, which is left out.
    pub blossom: Option<Box<PlantModel>>,
}

/// How much light a petal lets through.
pub const PETALS_PASS: f32 = 0.6;

/// Grows `p`. `detail` (0..1, 1 as written) draws its wood with fewer
/// sections and sides.
pub fn plant(p: &Plant, detail: f64) -> Result<PlantModel, String> {
    p.check()?;
    let p = &p.styled();
    let topo = skeleton::check(p)?;
    let mut sk = grow::grow(p, &topo)?;
    let blossom = p.blossom().map(|b| {
        let crown = grow::Skeleton {
            limbs: sk.limbs.clone(),
            leaves: std::mem::take(&mut sk.flowers),
            flowers: Vec::new(),
            envelope: sk.envelope,
            ground_area: sk.ground_area,
            leaf_area: 0.0,
        };
        let mut model = drawn(&b, &crown, detail)?;
        for m in std::iter::once(&mut model.full).chain(&mut model.levels) {
            (m.wood, m.wood_wind, m.branches) = Default::default();
        }
        Ok::<_, String>(Box::new(model))
    });
    Ok(PlantModel {
        blossom: blossom.transpose()?,
        ..drawn(p, &sk, detail)?
    })
}

/// `p` over its skeleton `sk`, as [`plant`] draws it.
fn drawn(p: &Plant, sk: &grow::Skeleton, detail: f64) -> Result<PlantModel, String> {
    if p.botanical {
        if p.leaf_mesh.is_some()
            || p.flower_mesh.is_some()
            || p.leaves.is_some_and(|l| l.shape != LeafShape::Blade)
            || p.canopy != Canopy::Leaves
        {
            return Err("botanical needs generated blades or flowers and a leaves canopy".into());
        }
        let petals = p.flowers.map_or(0, |f| f.petals.clamp(1, 32) as usize);
        let disk = 7 + 9 * leaves::FLORETS as usize;
        let vertices = sk.leaves.len() * 153 + sk.flowers.len() * (petals * 153 + disk);
        if vertices > 2_000_000 {
            return Err(
                "botanical exceeds two million vertices; reduce leaf or flower count".into(),
            );
        }
    }
    let detail = if detail.is_finite() {
        detail.clamp(1.0 / 64.0, 1.0)
    } else {
        1.0
    };
    let stride = (1.0 / detail).round().max(1.0) as usize;
    let mut grown = PlantMesh::default();
    let spans = leaves::grow_leaves(&mut grown, p, sk, leaves::Detail::Full);
    let deepest = sk.limbs.iter().map(|l| l.level).max().unwrap_or(0);
    // A style's crown is leaf-cluster cards however near; a palm's or a
    // flower's few leaves are its outline, and stay leaves.
    let styled = !p.form.is_life()
        && p.canopy == Canopy::Leaves
        && p.growth != Growth::Rosette
        && sk.envelope.is_some();
    let massed = (styled && p.form.simplicity >= desc::MASSED)
        .then(|| levels::massed(p, sk, &spans.leaves, detail));
    let mut drawn = (styled && massed.is_none())
        .then(|| clusters::cards(sk, &spans, &grown.leaves, p))
        .flatten();
    let mut full = match p.canopy {
        _ if massed.is_some() => PlantMesh::default(),
        _ if drawn.is_some() => {
            levels::wood_of(sk, &p.bark, |l| l.level < deepest.max(1), 2, 0.75 * detail)
        }
        Canopy::Leaves => levels::wood_of(sk, &p.bark, |_| true, stride, detail),
        Canopy::Masses => levels::wood_of(
            sk,
            &p.bark,
            |l| l.level + 1 < deepest.max(2),
            stride,
            detail,
        ),
    };
    match p.canopy {
        _ if massed.is_some() => {}
        _ if drawn.is_some() => {
            let near = &mut drawn.as_mut().expect("checked").near;
            full.take_leaves(std::mem::take(near));
        }
        Canopy::Leaves => full.take_leaves(grown.clone()),
        Canopy::Masses => {
            let count = (sk.leaves.len() / 300).clamp(3, 20);
            full.take_leaves(masses::masses(sk, &spans.leaves, &grown.leaves, count, 40));
        }
    }
    let (mut levels, atlas) = match massed {
        Some([near, far]) => {
            full = near;
            (vec![far], None)
        }
        None => levels::chain(p, sk, &full, &grown.leaves, &spans, drawn),
    };
    if let Some(tint) = wood::moss_tint(p) {
        for m in std::iter::once(&mut full).chain(&mut levels) {
            wood::moss(p, tint, &mut m.wood);
        }
    }
    // With cards, the leaves drawn as leaves read the atlas too (its own
    // tile: blades, sprigs, needles or white), so one material draws them all.
    let atlas = atlas.map(
        |levels::Atlas {
             rgba,
             own: [u0, v0, u1, v1],
         }| {
            for m in std::iter::once(&mut full).chain(&mut levels) {
                if m.leaf_kind != LeafKind::Leaves {
                    continue;
                }
                for uv in &mut m.leaves.uvs {
                    *uv = [
                        u0 + (u1 - u0) * uv[0].clamp(0.0, 1.0),
                        v0 + (v1 - v0) * uv[1].clamp(0.0, 1.0),
                    ];
                }
            }
            rgba
        },
    );
    let crown = sk.envelope.map(|env| {
        let [lo, hi] = env.bounds();
        let (mut sum, mut n) = ([0.0f64; 3], 0usize);
        for c in &grown.leaves.colors {
            for k in 0..3 {
                sum[k] += f64::from(c[k]);
            }
            n += 1;
        }
        CrownStats {
            centre: 0.5 * (lo + hi),
            half_extent: 0.5 * (hi - lo),
            base: lo.y,
            top: hi.y,
            albedo: sum.map(|s| (s / n.max(1) as f64) as f32),
            leaf_area: sk.leaf_area,
            ground_area: sk.ground_area,
        }
    });
    Ok(PlantModel {
        full,
        levels,
        atlas,
        crown,
        blossom: None,
    })
}

fn wind_of(sway: Sway, anchor: DVec3, flutter: f32) -> [f32; 8] {
    let (p, a) = (sway.pivot.as_vec3(), anchor.as_vec3());
    [p.x, p.y, p.z, sway.stiffness as f32, a.x, a.y, a.z, flutter]
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::{Vec2, Vec3, Vec3Swizzles};

    #[test]
    fn pine_shoots_fill_space_without_changing_the_tree_or_its_wind_anchors() {
        let (mut p, _) = Kind::Pine.plant();
        p.level[0].children = 3;
        p.level[1].children = 2;
        let shoots = plant(&p, 1.).unwrap();
        p.leaves.as_mut().unwrap().shape = LeafShape::Tuft;
        let cards = plant(&p, 1.).unwrap();
        assert_eq!(shoots.full.wood, cards.full.wood);
        assert_eq!(shoots.full.leaf_count, cards.full.leaf_count);
        assert!(!shoots.levels.is_empty() && shoots.atlas.is_some());
        // The first cards keep every twig; from there on they are too thin to see.
        assert_eq!(shoots.levels[0].branches, shoots.full.branches);
        let anchors = |m: &PlantMesh| {
            let mut joints = m.leaf_wind.clone();
            joints.dedup();
            joints
        };
        assert_eq!(anchors(&shoots.full), anchors(&cards.full));
        let mesh = &shoots.full.leaves;
        assert!(mesh.triangle_count() > cards.full.leaves.triangle_count());
        for tri in mesh.indices.as_chunks::<3>().0 {
            let point = |i: usize| glam::Vec3::from(mesh.positions[tri[i] as usize]);
            let area = (point(1) - point(0)).cross(point(2) - point(0)).length();
            assert!(area.is_finite() && area > 0.);
        }
    }

    /// A season takes the place of a leaf's own colour and its texture stays:
    /// what hue the texture holds, the autumn colour is dyed with.
    #[test]
    fn a_trees_hue_is_its_leaves_own_and_not_their_pictures() {
        for kind in [Kind::Oak, Kind::Birch, Kind::Willow, Kind::Cherry] {
            let (p, _) = kind.plant();
            let grown = plant(&p, 1.).unwrap();
            let mean = |m: &PlantMesh| {
                let colors = &m.leaves.colors;
                let sum = colors
                    .iter()
                    .fold(Vec3::ZERO, |a, c| a + Vec3::from_slice(c));
                sum / colors.len() as f32
            };
            let hue = |c: Vec3| c / c.max_element();
            let own = hue(mean(&grown.full));
            for level in &grown.levels {
                let seen = hue(mean(level));
                assert!(seen.abs_diff_eq(own, 0.06), "{kind:?}: {seen} of {own}");
            }
        }
    }

    #[test]
    fn ground_cover_keeps_its_blossoms_and_independent_wind_joints_at_distance() {
        for kind in [Kind::Daisy, Kind::Tulip, Kind::Fern] {
            let (p, _) = kind.plant();
            let grown = plant(&p, 1.).unwrap();
            let far = grown.levels.last().unwrap();
            let full = &grown.full;
            assert_eq!(far.flower_count, full.flower_count);
            assert_eq!(far.leaf_count, full.leaf_count);
            let joints = |m: &PlantMesh| {
                m.leaf_wind
                    .iter()
                    .map(|w| [w[0], w[1], w[2], w[3]].map(f32::to_bits))
                    .collect::<std::collections::BTreeSet<_>>()
            };
            assert_eq!(joints(far), joints(full));
            assert!(far.leaves.triangle_count() < full.leaves.triangle_count());
            assert!(far.wood.triangle_count() <= grown.levels[0].wood.triangle_count());
        }
    }

    #[test]
    fn a_botanical_plant_keeps_its_leaves_where_they_grew_on_its_first_level() {
        for kind in [Kind::Fern, Kind::Shrub] {
            let (mut p, _) = kind.plant();
            p.botanical = true;
            let grown = plant(&p, 1.).unwrap();
            let (full, near) = (&grown.full, &grown.levels[0]);
            assert_eq!(near.leaf_kind, LeafKind::Leaves);
            assert_eq!(near.leaf_count, full.leaf_count);
            assert_eq!(near.wood, full.wood);
            assert!(near.leaves.triangle_count() * 8 < full.leaves.triangle_count());
            let size = p.leaves.unwrap().size;
            // How far out every full leaf is still drawn, a shrub's in two
            // million triangles.
            assert!(
                near.error > 0. && near.error < 0.07 * size,
                "{}",
                near.error
            );
            assert!(grown.levels[1..].iter().all(|l| l.error > near.error));
            // Both read the same part of the leaves' texture.
            let span = |m: &PlantMesh| {
                m.leaves.uvs.iter().fold([1f32, 1., 0., 0.], |b, u| {
                    [
                        b[0].min(u[0]),
                        b[1].min(u[1]),
                        b[2].max(u[0]),
                        b[3].max(u[1]),
                    ]
                })
            };
            for (a, b) in span(near).into_iter().zip(span(full)) {
                assert!((a - b).abs() < 1e-5);
            }
        }
    }

    /// A leaf is lit on the side its triangle is wound to: wound the other
    /// way, a level's needles are lit from behind and its crown goes dark.
    #[test]
    fn a_conifers_needles_are_wound_to_the_side_they_are_lit_on() {
        for kind in [Kind::Pine, Kind::Fir, Kind::Spruce] {
            let grown = plant(&kind.plant().0, 1.).unwrap();
            let needles = grown
                .levels
                .iter()
                .filter(|l| l.leaf_kind == LeafKind::Leaves);
            for (l, m) in std::iter::once(&grown.full).chain(needles).enumerate() {
                let m = &m.leaves;
                let away = m.indices.as_chunks::<3>().0.iter().filter(|t| {
                    let [a, b, c] = t.map(|v| Vec3::from(m.positions[v as usize]));
                    let n: Vec3 = t.iter().map(|v| Vec3::from(m.normals[*v as usize])).sum();
                    (b - a).cross(c - a).dot(n) < 0.
                });
                let share = away.count() as f64 / m.triangle_count() as f64;
                assert!(share < 0.02, "{kind:?} {l}: {share}");
            }
        }
    }

    /// Ways this could fail: cards take another cluster's picture at their
    /// own size and thicken the crown, or stand on edge along a frond and
    /// vanish from above, or lie straight where a frond arches.
    #[test]
    fn a_crowns_cards_cover_what_its_leaves_do_from_the_side_and_from_above() {
        const SIDE: usize = 900;
        for kind in [
            Kind::Birch,
            Kind::Palm,
            Kind::Fern,
            Kind::Pine,
            Kind::Fir,
            Kind::Spruce,
        ] {
            let (p, _) = kind.plant();
            let grown = plant(&p, 1.).unwrap();
            let atlas = raster::Cut {
                side: ATLAS_TEXELS as usize,
                rgba: grown.atlas.as_ref().unwrap(),
            };
            let reach =
                (grown.full.leaves.positions.iter().flatten()).fold(0f32, |m, v| m.max(v.abs()));
            let scale = SIDE as f64 / f64::from(2. * reach);
            let side = [[0, 1], [2, 1]];
            let views = match kind {
                Kind::Birch => vec![(0, side[0]), (0, side[1]), (0, [0, 2])],
                Kind::Palm => vec![
                    (0, side[0]),
                    (0, side[1]),
                    (0, [0, 2]),
                    (1, side[0]),
                    (1, side[1]),
                ],
                _ => vec![(0, side[0]), (0, side[1]), (1, side[0]), (1, side[1])],
            };
            for (level, [x, y]) in views {
                let area = |m: &Mesh| {
                    let mut seen = raster::Target::new(SIDE);
                    for t in m.indices.as_chunks::<3>().0 {
                        let corner = t.map(|v| {
                            let (p, uv) = (m.positions[v as usize], m.uvs[v as usize]);
                            raster::Corner {
                                at: [p[x], p[y]].map(|v| f64::from(v + reach) * scale),
                                depth: 0.,
                                color: [0.; 3],
                                uv: uv.map(f64::from),
                            }
                        });
                        seen.triangle(corner, Some(&atlas));
                    }
                    seen.covered.iter().filter(|c| **c).count() as f64
                };
                let share = area(&grown.levels[level].leaves) / area(&grown.full.leaves);
                // A palm's hanging fronds, seen on edge, hide each other more
                // than their cards do. A fir's stay 0.09 to 0.13 short of its
                // shoots from seed to seed.
                let within = match kind {
                    Kind::Palm => 0.25,
                    Kind::Fir => 0.14,
                    _ => 0.12,
                };
                assert!(
                    (share - 1.).abs() < within,
                    "{kind:?} {level} [{x}, {y}]: {share}"
                );
            }
        }
    }

    /// Ways this could fail: a thin stem gives way to its force like a twig,
    /// so the slight plants of a set bend over, or a sapling of a kind does.
    #[test]
    fn a_slight_stem_stands_as_straight_as_a_stout_one() {
        let lean = |p: &Plant| {
            let sk = grow::grow(p, &skeleton::check(p).unwrap()).unwrap();
            let s = &sk.limbs[0].sections;
            let way = s[s.len() - 1].origin - s[0].origin;
            way.with_y(0.0).length() / way.y
        };
        let mut p = Kind::Pine.plant().0;
        let stout = lean(&p);
        for l in &mut p.level {
            l.length *= 0.3;
        }
        p.level[0].radius *= 0.25;
        p.unit *= 0.25;
        let slight = lean(&p);
        assert!((slight - stout).abs() < 0.02, "{slight}, {stout}");
    }

    /// Ways this could fail: a tree that says nothing of force has its thin
    /// twigs stood on end by it, a curtain in place of a crown, or they no
    /// longer turn to the light at all.
    #[test]
    fn a_trees_twigs_keep_their_angle_and_turn_a_little_to_the_light() {
        // A low broadleaf in three levels, as a game writes one.
        let mut p = Plant::default();
        for (l, (length, radius, children)) in (p.level.iter_mut()).zip([
            (5.6, 0.1, 20),
            (2.5, 0.55, 8),
            (1.2, 0.55, 9),
            (0.7, 0.55, 0),
        ]) {
            (l.length, l.radius, l.children) = (length, radius, children);
        }
        // How far off upright its last twigs end, in degrees, in order.
        let ends = |p: &Plant| {
            let sk = grow::grow(p, &skeleton::check(p).unwrap()).unwrap();
            let mut off: Vec<f64> = (sk.limbs.iter().filter(|l| l.level == 3))
                .map(|l| {
                    let [.., a, b] = &l.sections[..] else {
                        panic!("a twig of one section");
                    };
                    let up = (b.origin - a.origin).normalize().y;
                    og_core::math::double::acos(up.clamp(-1.0, 1.0)).to_degrees()
                })
                .collect();
            off.sort_by(f64::total_cmp);
            off
        };
        let usual = ends(&p);
        p.force_strength = 0.0;
        let free = ends(&p);
        let upright = usual.iter().filter(|a| **a < 20.0).count() as f64 / usual.len() as f64;
        assert!(upright < 0.15, "{upright} of its twigs stand on end");
        let middle = |v: &[f64]| v[v.len() / 2];
        let lift = middle(&free) - middle(&usual);
        assert!((3.0..30.0).contains(&lift), "they turn {lift} degrees up");
    }

    /// Ways this could fail: a branch's rows are read and its twigs still
    /// leave it all round, or their turns to the light tilt the spray.
    #[test]
    fn a_branch_in_two_rows_grows_a_level_spray() {
        let mut p = Kind::Oak.plant().0;
        // How far off the level plane through its parent a twig leaves it,
        // for its length.
        let off = |p: &Plant| {
            let sk = grow::grow(p, &skeleton::check(p).unwrap()).unwrap();
            let way = |l: &grow::Limb, k: usize| {
                (l.sections[k + 1].origin - l.sections[k].origin).normalize()
            };
            let (mut sum, mut n) = (0.0, 0.0);
            for l in sk.limbs.iter().filter(|l| l.level >= 2 && !l.dead) {
                let on = &sk.limbs[l.parent.unwrap().0];
                let near = |k: &usize| on.sections[*k].origin.distance(l.sections[0].origin);
                let k = (0..on.sections.len() - 1)
                    .min_by(|a, b| near(a).total_cmp(&near(b)))
                    .unwrap();
                let along = way(on, k);
                if along.y.abs() < 0.8 {
                    let above = along.cross(DVec3::Y).normalize().cross(along);
                    sum += way(l, 0).dot(above).abs();
                    n += 1.0;
                }
            }
            sum / n
        };
        let round = off(&p);
        p.level[2].rows = 2;
        p.level[3].rows = 2;
        let flat = off(&p);
        assert!(flat < 0.5 * round, "{flat} of {round}");
    }

    /// Ways this could fail: roots stop short, run out over the ground instead
    /// of into it, stand higher than the foot they leave, or never show.
    #[test]
    fn roots_run_out_from_the_foot_and_into_the_ground() {
        let mut tree = Kind::Pine.plant().0;
        tree.roots = Roots {
            count: 7,
            reach: 2.0,
            bare: 0.5,
        };
        let r = tree.level[0].radius as f32;
        let wood = plant(&tree, 1.0).unwrap().full.wood;
        let out: Vec<_> = (wood.positions.iter())
            .filter(|p| p[1] < 0.5 && Vec2::new(p[0], p[2]).length() > 3.0 * r)
            .collect();
        let reach = out
            .iter()
            .map(|p| Vec2::new(p[0], p[2]).length())
            .fold(0.0, f32::max);
        assert!((1.3..2.2).contains(&reach), "{reach}");
        assert!(out.iter().all(|p| p[1] < 0.6 * r));
        assert!(out.iter().any(|p| p[1] > 0.0));
        let end = out
            .iter()
            .filter(|p| Vec2::new(p[0], p[2]).length() > 0.9 * reach);
        assert!(end.map(|p| p[1]).fold(f32::MIN, f32::max) < 0.0);
    }

    /// Ways this could fail: moss moves the wood, keeps to one side of it or
    /// grows under limbs, or a far level drops it; lichen covers another share
    /// of the bark than it is told to.
    #[test]
    fn moss_leaves_room_on_the_stem_and_lichen_keeps_to_its_share() {
        let mut p = Kind::Oak.plant().0;
        let bare = plant(&p, 1.0).unwrap();
        p.moss = 0.6;
        let mossy = plant(&p, 1.0).unwrap();
        assert_eq!(mossy.full.wood.positions, bare.full.wood.positions);
        let models = (std::iter::once(&mossy.full).chain(&mossy.levels))
            .zip(std::iter::once(&bare.full).chain(&bare.levels));
        for (m, b) in models.filter(|(m, _)| !m.wood.positions.is_empty()) {
            let (m, b) = (&m.wood, &b.wood);
            // The share of red moss leaves of the bark where `of` holds, and
            // how much more of it the shade may cover there.
            let mean = |of: &dyn Fn([f32; 3], [f32; 3]) -> bool, v: &dyn Fn(usize) -> f32| {
                let kept: Vec<f32> = (0..m.positions.len())
                    .filter(|&i| of(m.positions[i], m.normals[i]))
                    .map(v)
                    .collect();
                kept.iter().sum::<f32>() / kept.len() as f32
            };
            let left = |of: &dyn Fn([f32; 3], [f32; 3]) -> bool| {
                mean(of, &|i| m.colors[i][0] / b.colors[i][0])
            };
            let room = |of: &dyn Fn([f32; 3], [f32; 3]) -> bool| mean(of, &|i| m.colors[i][3]);
            let stem =
                |p: [f32; 3]| Vec2::new(p[0], p[2]).length() < 0.6 && (1.0..2.5).contains(&p[1]);
            let north = room(&|p, n| stem(p) && n[2] < -0.7);
            let south = room(&|p, n| stem(p) && n[2] > 0.7);
            let above = left(&|p, n| p[1] > 5.0 && n[1] > 0.7);
            let below = left(&|p, n| p[1] > 5.0 && n[1] < -0.7);
            // Which side is damp shows once the plant stands, not here.
            assert!(north > 0.15 && south > 0.15, "{north} north, {south} south");
            assert!(above < below - 0.15, "{above} above, {below} below");
        }

        let clean = bark_texture(&p).0;
        for share in [0.2, 0.6] {
            p.bark.lichen = share;
            let crusted = bark_texture(&p).0;
            let covered = (crusted
                .as_chunks::<4>()
                .0
                .iter()
                .zip(clean.as_chunks::<4>().0))
            .filter(|(a, b)| a != b)
            .count();
            let covered = covered as f64 / (clean.len() / 4) as f64;
            assert!((covered - share).abs() < 0.12, "{covered} of {share}");
        }
    }

    /// Ways this could fail: the last whorl spreads nearly as wide as those
    /// under it and the crown stops flat, or the stem ends bare above it.
    #[test]
    fn a_conifers_crown_ends_in_a_leader() {
        for kind in [Kind::Pine, Kind::Fir, Kind::Spruce] {
            let mut p = kind.plant().0;
            // One that has kept its lead.
            p.veteran.rounding = 0.0;
            // The level of plain needles: the full one's pictures have empty
            // corners.
            let m = plant(&p, 1.).unwrap().levels.swap_remove(0);
            let top = m.leaves.positions.iter().fold(0f32, |t, p| t.max(p[1]));
            let stem = m.wood.positions.iter().fold(0f32, |t, p| t.max(p[1]));
            let tip =
                (m.wood.positions.iter()).fold([0f32; 3], |t, p| if p[1] > t[1] { *p } else { t });
            // The widest its needles reach from the stem in a slice of its
            // height, near enough straight over its upper half.
            let foot = (m
                .wood
                .positions
                .iter()
                .filter(|p| (p[1] / top - 0.5).abs() < 0.03))
            .fold(([0f32; 2], f32::MAX), |b, p| {
                let far = Vec2::new(p[0] - tip[0], p[2] - tip[2]).length();
                if far < b.1 { ([p[0], p[2]], far) } else { b }
            })
            .0;
            let wide = |from: f32, to: f32| {
                let within = m
                    .leaves
                    .positions
                    .iter()
                    .filter(|p| (from..to).contains(&(p[1] / top)));
                within.fold(0f32, |w, p| {
                    let t = 2. * (p[1] / top - 0.5);
                    let at = [
                        foot[0] + (tip[0] - foot[0]) * t,
                        foot[1] + (tip[2] - foot[1]) * t,
                    ];
                    w.max(Vec2::new(p[0] - at[0], p[2] - at[1]).length())
                })
            };
            let (end, whole) = (wide(0.975, 1.1), wide(0., 1.1));
            assert!(end < 0.125 * whole, "{kind:?}: {end} of {whole}");
            assert!(top > stem, "{kind:?}: bare from {top} to {stem}");
        }
    }

    /// Ways this could fail: a year's limbs crowd at one height and the crown
    /// is tufts on a bare pole.
    #[test]
    fn a_spruces_crown_has_no_gaps() {
        for seed in 1..9 {
            let mut p = Kind::Spruce.plant().0;
            (p.seed, p.stand) = (seed, 5.0);
            let m = plant(&p, 1.).unwrap().full;
            let top = m.leaves.positions.iter().fold(0f32, |t, p| t.max(p[1]));
            // Half a metre each.
            let mut slices = [0usize; 12];
            for p in &m.leaves.positions {
                let at = (p[1] / top - 0.6) / 0.35;
                if (0.0..1.0).contains(&at) {
                    slices[(at * 12.0) as usize] += 1;
                }
            }
            let mean = slices.iter().sum::<usize>() / slices.len();
            let least = *slices.iter().min().unwrap();
            assert!(4 * least > mean, "seed {seed}: {least} of {mean}");
        }
    }

    /// Ways this could fail: a spruce among others loses its widest limbs
    /// with its lower stem and stands as a thin column, or keeps its limbs
    /// to the ground.
    #[test]
    fn a_spruce_in_a_wood_is_nearly_as_wide_as_one_alone() {
        let crown = |stand: f64| {
            let (mut wide, mut deep) = (0.0, 0.0);
            for seed in 1..7 {
                let mut p = Kind::Spruce.plant().0;
                (p.seed, p.stand) = (seed, stand);
                let m = plant(&p, 1.).unwrap().full;
                let mut high: Vec<f32> = m.leaves.positions.iter().map(|p| p[1]).collect();
                high.sort_by(f32::total_cmp);
                let (foot, top) = (high[high.len() / 50], high[high.len() - 1]);
                let mut out: Vec<f32> = m
                    .leaves
                    .positions
                    .iter()
                    .filter(|p| p[1] < foot + 0.33 * (top - foot))
                    .map(|p| glam::Vec2::new(p[0], p[2]).length())
                    .collect();
                out.sort_by(f32::total_cmp);
                wide += out[out.len() * 9 / 10] / 6.0;
                deep += (top - foot) / top / 6.0;
            }
            (wide, deep)
        };
        let ((wood, deep), (alone, whole)) = (crown(5.0), crown(0.0));
        assert!(wood > 0.75 * alone, "{wood} m of {alone} m");
        assert!((0.4..0.72).contains(&deep) && whole > 0.8, "{deep} {whole}");
    }

    /// Ways this could fail: a face reads both halves of the texture, the
    /// young bark starts at another height than it is told to, a limb wears
    /// the old, or the strips leave a gap in the stem.
    #[test]
    fn an_old_pines_young_bark_starts_up_its_trunk() {
        let mut p = Kind::Pine.plant().0;
        // Its foot is clear of limbs, which are young all the way down.
        p.stand = 3.0;
        let mut upper = p.bark.upper.unwrap();
        (upper.from, upper.fade) = (0.5, 0.1);
        p.bark.upper = Some(upper);
        let grown = plant(&p, 1.0).unwrap();
        p.bark.upper = None;
        let plain = plant(&p, 1.0).unwrap();
        for (m, plain) in std::iter::once((&grown.full, &plain.full))
            .chain(grown.levels.iter().zip(&plain.levels))
        {
            let w = &m.wood;
            let top = w.positions.iter().map(|p| p[1]).fold(0.0, f32::max);
            let mut seen = [0, 0];
            let mut area = 0.0;
            for t in w.indices.as_chunks::<3>().0 {
                let at = t.map(|i| glam::Vec3::from(w.positions[i as usize]));
                area += (at[1] - at[0]).cross(at[2] - at[0]).length();
                let u = t.map(|i| w.uvs[i as usize][0]);
                let young = u.iter().all(|u| *u >= 0.5);
                assert!(young || u.iter().all(|u| *u <= 0.5), "{u:?}");
                let mid = (at[0] + at[1] + at[2]) / 3.0;
                if mid.xz().length() < 0.4 && mid.y < 0.35 * top {
                    assert!(!young, "{mid}");
                    seen[0] += 1;
                } else if mid.xz().length() > 0.8 || mid.y > 0.8 * top {
                    assert!(young, "{mid}");
                    seen[1] += 1;
                }
            }
            assert!(seen[0] > 0 && seen[1] > 0);
            let whole: f32 = (plain.wood.indices.as_chunks::<3>().0.iter())
                .map(|t| {
                    let at = t.map(|i| glam::Vec3::from(plain.wood.positions[i as usize]));
                    (at[1] - at[0]).cross(at[2] - at[0]).length()
                })
                .sum();
            assert!((area / whole - 1.0).abs() < 0.08, "{area} {whole}");
        }
    }

    #[test]
    fn slight_competition_preserves_seeded_branch_directions() {
        for kind in [Kind::Oak, Kind::Pine] {
            let (mut p, _) = kind.plant();
            p.levels = 1;
            p.level[0].children = 9;
            p.level[1].sections = 1;
            p.leaves = None;
            p.crown.competition = 0.0;
            let free = plant(&p, 1.0).unwrap().full.wood.positions;
            p.crown.competition = 1e-6;
            let competing = plant(&p, 1.0).unwrap().full.wood.positions;
            assert_eq!(free.len(), competing.len());
            for (a, b) in free.into_iter().zip(competing) {
                assert!(glam::Vec3::from(a).distance(b.into()) < 0.002);
            }
        }
    }

    /// A ring of wood lit as its own tube shows a hard edge round every limb:
    /// where one leaves the trunk it is lit as the trunk's side there is.
    #[test]
    fn a_limb_is_lit_as_its_trunk_where_it_leaves_it() {
        let (mut p, _) = Kind::Oak.plant();
        (p.levels, p.leaves) = (1, None);
        p.level[0].gnarliness = 0.0;
        p.force_strength = 0.0;
        let wood = plant(&p, 1.0).unwrap().full.wood;
        // The trunk's own rings come first, a column of them on its axis.
        let sides = p.level[0].segments as usize + 1;
        let trunk = wood.positions.chunks(sides).take_while(|r| {
            let middle = r.iter().skip(1).map(|v| DVec3::from(v.map(f64::from)));
            let middle = middle.sum::<DVec3>() / (sides - 1) as f64;
            middle.with_y(0.0).length() < 0.05
        });
        let rings: Vec<(f64, f64)> = trunk
            .map(|r| {
                let out = r
                    .iter()
                    .map(|v| og_core::math::double::hypot(f64::from(v[0]), f64::from(v[2])));
                (f64::from(r[0][1]), out.sum::<f64>() / sides as f64)
            })
            .collect();
        let of_trunk = rings.len() * sides;
        let (mut met, mut lit) = (0, 0.0);
        for (v, n) in wood.positions.iter().zip(&wood.normals).skip(of_trunk) {
            let at = DVec3::from(v.map(f64::from));
            let Some(w) = rings.windows(2).find(|w| (w[0].0..w[1].0).contains(&at.y)) else {
                continue;
            };
            let radius = w[0].1 + (w[1].1 - w[0].1) * (at.y - w[0].0) / (w[1].0 - w[0].0);
            let out = at.with_y(0.0);
            if (out.length() - radius).abs() < 0.03 {
                met += 1;
                lit += out.normalize().dot(DVec3::from(n.map(f64::from)));
            }
        }
        assert!(
            met > 20,
            "{met} of its limbs' points lie by the trunk's side"
        );
        assert!(lit / f64::from(met) > 0.75, "{}", lit / f64::from(met));
    }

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

    /// Ways this could fail: needles grow with the shoot that bears them, as
    /// wide as leaves up close, or a shoot told longer ones bears more leaf.
    #[test]
    fn a_shoots_needles_are_as_long_as_told_and_change_no_crown() {
        let sprigs = |needle: f64, size: f64| {
            let (mut p, _) = Kind::Pine.plant();
            let l = p.leaves.as_mut().unwrap();
            (l.needle, l.size) = (needle, size);
            let grown = plant(&p, 1.0).unwrap();
            // A sprig's first triangle starts with its foot, corner to corner
            // of its picture.
            let mesh = &grown.full.leaves;
            let wide: Vec<f64> = (mesh.indices.as_chunks::<3>().0.iter())
                .map(|t| t.map(|v| v as usize))
                .filter(|&[a, b, _]| {
                    let (a, b) = (mesh.uvs[a], mesh.uvs[b]);
                    a[1] == b[1] && a[0] != b[0]
                })
                .map(|[a, b, _]| Vec3::from(mesh.positions[a]).distance(mesh.positions[b].into()))
                .map(f64::from)
                .collect();
            let mean = wide.iter().sum::<f64>() / wide.len() as f64;
            (mean, grown.crown.unwrap().leaf_area)
        };
        let (long, leaf) = sprigs(0.055, 0.5);
        let (short, same) = sprigs(0.02, 0.5);
        let (small, _) = sprigs(0.055, 0.3);
        assert!(short < 0.6 * long, "{short} {long}");
        assert!((small / long - 1.0).abs() < 0.3, "{small} {long}");
        assert!((same / leaf - 1.0).abs() < 0.1, "{same} {leaf}");
    }

    /// A tuft whose needles all face its crown's way shines white at once.
    #[test]
    fn a_conifers_tuft_never_shines_as_one() {
        for kind in [Kind::Pine, Kind::Fir, Kind::Spruce] {
            let grown = plant(&kind.plant().0, 1.0).unwrap().full;
            let mut tufts: std::collections::BTreeMap<_, Vec<glam::Vec3>> = Default::default();
            for (n, w) in grown.leaves.normals.iter().zip(&grown.leaf_wind) {
                let joint = w.map(f32::to_bits);
                tufts.entry(joint).or_default().push((*n).into());
            }
            for tuft in tufts.values() {
                // After the four of its twig.
                let needles = &tuft[4..];
                for n in needles {
                    let alike = needles.iter().filter(|m| m.dot(*n).abs() > 0.9).count();
                    assert!(
                        2 * alike < needles.len(),
                        "{kind:?}: {alike} of {}",
                        needles.len()
                    );
                }
            }
        }
    }
}
