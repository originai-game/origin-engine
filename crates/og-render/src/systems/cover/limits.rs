//! What a scene's covers lose to the renderer's bounds, cover by cover:
//! the covers a terrain's field weighs ([`MAX_COVERS`]) and the density
//! maps it reads ([`MAX_DENSITY_MAPS`]), and the rules one placement job
//! holds ([`MAX_RULES`]). Each place that bounds asks here what it keeps,
//! so what is left out is what [`of`] names. It names too, for each of the
//! terrains that make up a larger ground, the cover that reads furthest
//! past the halo it was given ([`short_halo`]), and each cover with ground
//! in reach its terrain has no room to hold ([`unheld`]).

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

/// The cover on terrain `t`, one of several cut from one field, that
/// decides by ground furthest past its halo: it is drawn all the same, and
/// may crowd or miss its neighbour's across the edge.
fn short_halo(
    scene: &crate::RenderScene,
    t: usize,
    grown: &[Grown],
    placing: &[(usize, crate::scatter::TerrainScatter)],
    canopies: &[u32],
) -> Option<(Grown, String)> {
    let terrain = &scene.world.terrains[t];
    let layout = scene.terrain_layout(terrain.terrain)?;
    if layout.start == [0, 0] && layout.halo == 0 {
        return None;
    }
    let ground = super::ground::ground_of(&layout, &terrain.layers, terrain.moisture);
    let cell = layout.cell().min_element();
    let has = |rules: &[og_cover::rules::Rule]| {
        // Layers past the edge are known only where the map holds them.
        let painted = layout.control > 0 && rules.iter().any(|r| r.presence.is_some());
        if painted && !layout.halo_control {
            0
        } else {
            layout.halo
        }
    };
    // How many samples `rules` need, past what they read apart from it.
    let needs = |rules: &[og_cover::rules::Rule], apart: u32| {
        let margin = super::edits::read_margin(rules, &ground.ground, &ground.rasters);
        ((apart as f32 / og_cover::fixed::UNITS as f32 + margin) / cell).ceil() as u32
    };
    let (g, needs, has) = grown
        .iter()
        .map(|&g| match g {
            Grown::Blades(i) => {
                let rules = [scene.world.grass[i].grass.rule()];
                (g, needs(&rules, 0), has(&rules))
            }
            Grown::Copies(p) => {
                let ctx = ScatterContext::of(placing, canopies, p, terrain.layers.len());
                let rules = ctx.rules(&placing[p].1);
                (
                    g,
                    needs(&rules, og_cover::grid::reach(&rules) + 1),
                    has(&rules),
                )
            }
        })
        .filter(|(_, needs, has)| needs > has)
        .max_by_key(|(_, needs, has)| needs - has)?;
    let metres = |n: u32| n as f32 * cell;
    Some((
        g,
        format!(
            "its terrain, from sample ({}, {}) of its world, knows {:.1} m of the ground past its edges and this cover decides by {:.1} m of it, {:.1} m short: plants may crowd or miss each other across an edge. Give og.procgen.terrainTile and og.terrain.create a halo of {needs}",
            layout.start[0],
            layout.start[1],
            metres(has),
            metres(needs),
            metres(needs - has),
        ),
    ))
}

/// Notes in `out`, once a cover, that `cover` stands on nothing where its
/// terrain's finest tiles are left out: the terrain, cut by `layout`, has
/// room for `held` of its tiles.
pub(crate) fn unheld(
    out: &mut Vec<CoverLimit>,
    cover: CoverRef,
    layout: &crate::terrain_tiles::TerrainLayout,
    held: u32,
) {
    if out.iter().any(|l| l.cover == cover) {
        return;
    }
    out.push(CoverLimit {
        cover,
        what: format!(
            "its terrain of {} x {} samples is cut into {} tiles and has room for {held}: the cover is missing from the ground within its reach whose finest tiles are left out. Cut the ground into terrains of at most {} samples a side, each with a halo (og.procgen.terrainTile)",
            layout.columns,
            layout.rows,
            layout.tile_count(),
            held_whole(layout.tile, held),
        ),
    });
}

/// The samples a side of the largest square terrain, of whole tiles of
/// `tile` quads doubling, whose every level is within `held` tiles.
fn held_whole(tile: u32, held: u32) -> u32 {
    let (mut side, mut all) = (1, 1);
    while all + 4 * side * side <= held {
        side *= 2;
        all += side * side;
    }
    side * tile + 1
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
        if let Some((g, what)) = short_halo(scene, t, &grown, &placing, canopies) {
            out.push(CoverLimit {
                cover: name(g),
                what,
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::terrain_tiles::TerrainLayout;

    #[test]
    fn a_terrain_of_the_size_named_fits_the_room_and_one_twice_as_wide_does_not() {
        for held in 8..=400 {
            let quads = held_whole(128, held) - 1;
            let tiles = |quads: u32| {
                let n = quads + 1;
                TerrainLayout::new(glam::Vec2::splat(quads as f32), n, n, 128, None)
                    .unwrap()
                    .tile_count()
            };
            assert!(tiles(quads) <= held, "{held}");
            assert!(tiles(2 * quads) > held, "{held}");
        }
    }
}
