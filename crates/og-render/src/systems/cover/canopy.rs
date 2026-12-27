//! The canopy a cover's copies hold over the ground: a leafy plant
//! [`CANOPY_HEIGHT`] tall is a tree, its crown measured from its leaves
//! (`MeshFoliage`). The cover field draws it past the copies' reach
//! (`cover/field_inputs.rs`), and the placement kernel reads it as the
//! shade over the covers placed after it (og-cover's `canopy`): one crown,
//! so what thins under a wood thins under the wood the field shows.

use super::field_mesh::MeshLooks;
use crate::scatter::{ScatterDraw, TerrainScatter};
use glam::Vec3;
use og_cover::fixed::ONE;

/// The height (m) from which a leafy plant's crown is a canopy over the
/// ground and no longer cover on it.
pub(crate) const CANOPY_HEIGHT: f32 = 3.0;

/// A tree cover's crowns.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Crown {
    /// Its leaves' mean albedo (linear).
    pub albedo: Vec3,
    /// The sky its crowns hide per square metre before they overlap,
    /// where its copies all grow: each crown's disc, darkened through by
    /// its leaves along a mean path of 4/3 its half height.
    pub fill: f32,
    /// The crowns' tops (m) and their depth over their radius.
    pub height: f32,
    pub aspect: f32,
    /// Its leaves' mesh's bounding radius, in the mesh's units.
    pub radius: f32,
}

impl Crown {
    /// The share of the sky it shuts where its copies all grow (Q16): its
    /// crowns laid at random over one another.
    pub(crate) fn share(&self) -> u32 {
        ((1.0 - (-self.fill.max(0.0)).exp()) * ONE as f32) as u32
    }
}

/// One tree's crown as the shade under it, at scale 1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Shade {
    /// Its middle from the tree's foot, its radius and its top (m).
    pub middle: Vec3,
    pub radius: f32,
    pub top: f32,
    /// The share of the sky it hides.
    pub opacity: f32,
}

/// The trees the scene's instance sets stand (a copy too short for one is
/// left to whoever reads its scale).
pub(crate) fn standing(
    scene: &crate::RenderScene,
    looks: &mut MeshLooks,
) -> Vec<super::clear::Trees> {
    let all = &scene.world.scatters;
    (all.iter().enumerate())
        .filter(|(_, d)| d.with.is_none())
        .filter_map(|(i, d)| {
            let from = d.instances?;
            let set = scene.world.instance_sets.get(&from.set)?.clone();
            let leaves = (all.iter().enumerate())
                .filter(|(k, _)| ScatterDraw::placed_by(all, *k) == i)
                .find_map(|(_, d)| {
                    let f = scene.mesh_foliage(d.mesh)?;
                    (f.leaves && f.albedo.max_element() > 0.0).then_some((d, f))
                });
            let (leafy, f) = leaves?;
            let look = looks.of(scene, leafy.mesh)?;
            let (radius, depth, opacity) = filled(f, &look);
            Some(super::clear::Trees {
                set,
                kind: from.kind,
                transform: from.transform,
                crown: Shade {
                    middle: Vec3::Y * (look.top - depth),
                    radius,
                    top: look.top,
                    opacity,
                },
            })
        })
        .collect()
}

/// The crown leaves fill (their ellipsoid, else the mesh's box): its radius,
/// half its height and the share of the sky it hides.
fn filled(f: &crate::meshlet::MeshFoliage, look: &super::field_mesh::MeshLook) -> (f32, f32, f32) {
    if f.crown.min_element() > 0.0 {
        let tau = f.extinction.max(0.0) * f.crown.y * 4.0 / 3.0;
        ((f.crown.x * f.crown.z).sqrt(), f.crown.y, tau / (1.0 + tau))
    } else {
        (look.half.max_element(), look.top * 0.5, 1.0)
    }
}

/// The crowns of the copies of `parts` (one plant, placed by `s`); `None`
/// where it is no tree: shrubs, ferns and flowers stay on the ground, lay
/// no litter and shut no sky.
pub(crate) fn crown_of(
    scene: &crate::RenderScene,
    s: &TerrainScatter,
    parts: &[&ScatterDraw],
    looks: &mut MeshLooks,
) -> Option<Crown> {
    let scale = 0.5 * (s.scale[0] + s.scale[1]).max(0.0);
    let (d, f) = parts.iter().find_map(|d| {
        let f = scene.mesh_foliage(d.mesh)?;
        (f.leaves && f.albedo.max_element() > 0.0).then_some((d, f))
    })?;
    let look = looks.of(scene, d.mesh)?;
    if look.top * scale < CANOPY_HEIGHT {
        return None;
    }
    let (radius, depth, opacity) = filled(f, &look);
    let hidden = std::f32::consts::PI * radius * radius * opacity * scale * scale;
    Some(Crown {
        albedo: f.albedo,
        fill: s.density.max(0.0) * hidden,
        height: look.top * scale,
        aspect: depth / radius.max(1e-3),
        radius: look.radius,
    })
}

/// What shuts the sky over a frame's covers: the canopy each placing scatter
/// holds ([`shares`]) and the trees of its instance sets.
pub(crate) struct Canopies {
    pub shares: Vec<u32>,
    pub trees: Vec<super::clear::Trees>,
}

/// The canopy of each placing scatter of `scene`
/// ([`ScatterDraw::placing`]'s order; [`Crown::share`], 0 for what is no
/// tree or follows an instance set).
pub(crate) fn shares(scene: &crate::RenderScene, looks: &mut MeshLooks) -> Vec<u32> {
    let all = &scene.world.scatters;
    let (placing, slots) = ScatterDraw::placing(all);
    placing
        .iter()
        .enumerate()
        .map(|(p, (terrain, s))| {
            if *terrain == usize::MAX {
                return 0;
            }
            let parts = ScatterDraw::plant(all, &slots, p);
            crown_of(scene, s, &parts, looks).map_or(0, |c| c.share())
        })
        .collect()
}
