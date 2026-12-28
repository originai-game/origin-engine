//! What a terrain's edits in place ([`crate::RenderScene::edit_terrain`])
//! leave stale of what grows on it: only what read the ground inside an
//! edited region. A cover's chunks (the blades' cache, the scatters'
//! placed chunks) keep what they hold away from the regions; the rest go.

use super::shade::Changes;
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

/// Whether any of `rules` reads the shade of the trees that stand on the
/// ground (og-cover `canopy`) or lies where they shed: the others grow the
/// same as those come and go.
pub(crate) fn shaded(rules: &[Rule]) -> bool {
    rules
        .iter()
        .any(|r| r.shade.is_some() || r.moisture.is_some() || r.fallen.is_some())
}

/// The shade a job was uploaded with: its name and its raster.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Uploaded {
    pub id: u64,
    raster: Raster,
}

impl Uploaded {
    /// The whole of `job` was, under `shade`.
    pub(crate) fn whole(job: &og_cover::gpu::Job, shade: &Changes) -> Uploaded {
        Uploaded {
            id: shade.id,
            raster: job.gpu.standing,
        }
    }

    /// Brings `buffer`, which holds `job` but for its shade, to `shade`:
    /// the rows that changed, or all of it where they lie elsewhere.
    pub(crate) fn follow(
        &mut self,
        queue: &wgpu::Queue,
        buffer: &wgpu::Buffer,
        job: &og_cover::gpu::Job,
        shade: &Changes,
    ) {
        let now = Uploaded::whole(job, shade);
        let changed = shade.since(self.id).filter(|_| self.raster == now.raster);
        match changed {
            Some(changed) => {
                let rows = changed.iter().map(|(_, [lo, hi])| (lo.y, hi.y));
                if let Some((lo, hi)) = rows.reduce(|a, b| (a.0.min(b.0), a.1.max(b.1))) {
                    for (at, bytes) in job.tree_rows(lo..=hi) {
                        crate::traffic::write_buffer(queue, buffer, at, &bytes);
                    }
                }
            }
            None => crate::traffic::write_buffer(queue, buffer, 0, &job.bytes()),
        }
        *self = now;
    }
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
