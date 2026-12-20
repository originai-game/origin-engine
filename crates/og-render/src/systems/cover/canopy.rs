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
    // The crown its leaves fill (their ellipsoid, else the mesh's box).
    let (radius, depth, opacity) = if f.crown.min_element() > 0.0 {
        let r = (f.crown.x * f.crown.z).sqrt();
        let tau = f.extinction.max(0.0) * f.crown.y * 4.0 / 3.0;
        (r, f.crown.y, tau / (1.0 + tau))
    } else {
        (look.half.max_element(), look.top * 0.5, 1.0)
    };
    let hidden = std::f32::consts::PI * radius * radius * opacity * scale * scale;
    Some(Crown {
        albedo: f.albedo,
        fill: s.density.max(0.0) * hidden,
        height: look.top * scale,
        aspect: depth / radius.max(1e-3),
        radius: look.radius,
    })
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
            let parts: Vec<&ScatterDraw> = all
                .iter()
                .zip(&slots)
                .filter(|&(_, &slot)| slot == p)
                .map(|(d, _)| d)
                .collect();
            crown_of(scene, s, &parts, looks).map_or(0, |c| c.share())
        })
        .collect()
}
