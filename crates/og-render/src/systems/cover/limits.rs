//! What a scene's covers lose to the renderer's bounds, cover by cover:
//! the covers a terrain's field weighs ([`MAX_COVERS`]) and the density
//! maps it reads ([`MAX_DENSITY_MAPS`]), and the rules one placement job
//! holds ([`MAX_RULES`]). Each place that bounds asks here what it keeps,
//! so what is left out is what [`of`] names.

use super::field_inputs::{MAX_COVERS, MAX_DENSITY_MAPS};
use crate::scatter::{ScatterContext, ScatterDraw};
use og_cover::gpu::MAX_RULES;

/// A cover of the scene.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CoverRef {
    /// A field of blades: its index in the scene's grass.
    Blades(usize),
    /// Copies: their scatter's id ([`ScatterDraw::id`]).
    Copies(u64),
}

/// What a cover is left out of.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CoverLimit {
    pub cover: CoverRef,
    pub what: String,
}

/// What grows on a terrain: a field of blades (its index in the scene's
/// grass) or a placing scatter (its place in [`ScatterDraw::placing`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Grown {
    Blades(usize),
    Copies(usize),
}

/// What grows on terrain `terrain` of `scene`, in the order its field
/// weighs it: the usable fields of blades, then the placing scatters. The
/// field takes the first [`MAX_COVERS`].
pub(crate) fn grown_on(scene: &crate::RenderScene, terrain: usize) -> Vec<Grown> {
    let blades = scene
        .world
        .grass
        .iter()
        .enumerate()
        .filter(|(_, d)| d.terrain == terrain && d.grass.usable())
        .map(|(i, _)| Grown::Blades(i));
    let (placing, _) = ScatterDraw::placing(&scene.world.scatters);
    let copies = placing
        .iter()
        .enumerate()
        .filter(|(_, (t, _))| *t == terrain)
        .map(|(p, _)| Grown::Copies(p));
    blades.chain(copies.collect::<Vec<_>>()).collect()
}

/// The covers of `scene` the renderer's bounds leave out of something,
/// and of what (`canopies`: each placing scatter's canopy,
/// `cover/canopy.rs`).
pub(crate) fn of(scene: &crate::RenderScene, canopies: &[u32]) -> Vec<CoverLimit> {
    let all = &scene.world.scatters;
    let (placing, slots) = ScatterDraw::placing(all);
    let copies = |p: usize| {
        let i = slots.iter().position(|&s| s == p).unwrap_or(0);
        CoverRef::Copies(all[i].id)
    };
    let name = |g: Grown| match g {
        Grown::Blades(i) => CoverRef::Blades(i),
        Grown::Copies(p) => copies(p),
    };
    let mut out = Vec::new();
    for (t, terrain) in scene.world.terrains.iter().enumerate() {
        let grown = grown_on(scene, t);
        for &g in grown.iter().skip(MAX_COVERS) {
            out.push(CoverLimit {
                cover: name(g),
                what: format!(
                    "its terrain's far field weighs {MAX_COVERS} covers and this one is past them: beyond its blades or copies the ground takes none of its colour and it holds no canopy"
                ),
            });
        }
        // The field reads the density maps of the first covers that
        // bring one.
        let mut maps: Vec<crate::TextureHandle> = Vec::new();
        for &g in grown.iter().take(MAX_COVERS) {
            let map = match g {
                Grown::Blades(i) => scene.world.grass[i].grass.density_map,
                Grown::Copies(p) => placing[p].1.density_map,
            };
            let Some(map) = map else { continue };
            if maps.contains(&map) {
                continue;
            }
            if maps.len() == MAX_DENSITY_MAPS {
                out.push(CoverLimit {
                    cover: name(g),
                    what: format!(
                        "its terrain's far field reads {MAX_DENSITY_MAPS} density maps and this one's is past them: beyond its blades or copies the ground shows it as if it had none"
                    ),
                });
            } else {
                maps.push(map);
            }
        }
        // A placement job holds a cover's rule and those placed before it.
        for (p, _) in placing.iter().enumerate().filter(|(_, (d, _))| *d == t) {
            let before = ScatterContext::of(&placing, &[], p, terrain.layers.len()).before;
            if before.len() + 1 > MAX_RULES {
                out.push(CoverLimit {
                    cover: copies(p),
                    what: format!(
                        "{} covers are placed before it on its terrain and a placement holds {MAX_RULES}: none of its copies is placed",
                        before.len()
                    ),
                });
            }
        }
        // A field of blades that grows by shade or moisture is placed
        // after the covers that hold a canopy.
        for (i, d) in scene.world.grass.iter().enumerate() {
            let rule = d.grass.rule();
            if d.terrain != t || (rule.shade.is_none() && rule.moisture.is_none()) {
                continue;
            }
            let held = ScatterDraw::canopy_rules(all, canopies, t, terrain.layers.len()).len();
            if held > MAX_RULES - 1 {
                out.push(CoverLimit {
                    cover: CoverRef::Blades(i),
                    what: format!(
                        "{held} covers hold a canopy over its terrain and its blades grow under the first {} placed",
                        MAX_RULES - 1
                    ),
                });
            }
        }
    }
    out
}
