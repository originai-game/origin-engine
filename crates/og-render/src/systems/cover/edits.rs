//! What a terrain's edits in place ([`crate::RenderScene::edit_terrain`])
//! leave stale of what grows on it: only what read the ground inside an
//! edited region. A cover's chunks (the blades' cache, the scatters'
//! placed chunks) keep what they hold away from the regions; the rest go.

use glam::Vec2;
use og_cover::raster::Raster;
use og_cover::rules::{Ground, Rule};

/// The regions terrain data `data` was edited in since `revision` (its
/// space, metres from its centre), each grown by `margin`; `None` when it
/// was replaced whole since (or the scene's log no longer reaches back):
/// then all that grows on it is stale.
pub(crate) fn since(
    scene: &crate::RenderScene,
    data: usize,
    revision: u64,
    margin: f32,
) -> Option<Vec<(Vec2, Vec2)>> {
    let edits = scene.terrain_edits_since(data, revision)?;
    Some(
        edits
            .into_iter()
            .map(|(lo, hi)| (lo - margin, hi + margin))
            .collect(),
    )
}

/// Whether the rectangle `lo`..`hi` meets one of `regions`.
pub(crate) fn touches(regions: &[(Vec2, Vec2)], lo: Vec2, hi: Vec2) -> bool {
    regions
        .iter()
        .any(|(a, b)| a.x <= hi.x && lo.x <= b.x && a.y <= hi.y && lo.y <= b.y)
}

/// How far from a point the placement kernel reads the ground to decide
/// it (m): a rule's presence up to one and a half edge widths away
/// (og-cover `chance`: the edge's wander and a copy's spread across it),
/// each read bilinear over a texel of its raster, and the height a field
/// cell around for its slope.
pub(crate) fn read_margin(rules: &[Rule], ground: &Ground, rasters: &[Raster]) -> f32 {
    let texel = rasters
        .iter()
        .map(|r| r.step[0].max(r.step[1]))
        .max()
        .unwrap_or(0);
    let edge = rules
        .iter()
        .map(|r| og_cover::rules::prepare(r, ground, rasters).width)
        .max()
        .unwrap_or(0);
    (edge as f32 * 1.5 + 2.0 * texel as f32) / og_cover::fixed::UNITS as f32
}
