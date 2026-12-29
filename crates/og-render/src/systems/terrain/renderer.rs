//! Terrain renderer initialization, tile uploads and frame preparation.

use super::*;

mod data;
mod draw;
mod far;
mod pack;
mod pipelines;
mod prepare;
mod stamps;

pub(crate) use draw::*;
pub(crate) use far::{FAR_FORMAT, FarAlbedo, FarBake, FarBaker, encode_far};
pub(super) use pack::{KindKey, LayerMaps, LayerPacker, MapsKey};
pub(crate) use prepare::*;

impl TerrainRenderer {
    /// Draw the lit pass into a target of `samples` per pixel from now on.
    pub(crate) fn set_samples(&mut self, samples: u32) {
        let passes = &self.passes;
        for lit in (passes.lit.iter().flatten())
            .chain(passes.stamp_lit.iter().flatten())
            .chain([&passes.seam])
        {
            for variant in lit.each() {
                variant.set_samples(samples);
            }
        }
    }

    /// The features the ground is drawn with where nothing has pressed it,
    /// and where something has. A frame without marks has one set for both.
    fn features_of(&self, scene: &crate::RenderScene) -> [Features; 2] {
        let marked = !scene.world.ground_marks.is_empty();
        let without = if marked {
            self.features.without(Features::MARKS)
        } else {
            self.features
        };
        [without, self.features]
    }

    /// Start the frame's longest compiles before tile upload: those of the
    /// terrains still waiting to be drawn too.
    pub(crate) fn start_passes(
        &self,
        scene: &crate::RenderScene,
        prepass: bool,
        stamp_views: &[crate::frame::Frustum],
    ) {
        use crate::deferred::Start;
        let passes = &self.passes;
        let ground = self.features_of(scene);
        if prepass
            && self
                .features
                .contains(crate::pipeline_features::Features::SEAM)
        {
            passes.seam.start(ground[0]);
            self.seam.start();
        }
        for (index, t) in scene.world.terrains.iter().enumerate() {
            let Some(lay) = scene.terrain_layout(t.terrain) else {
                continue;
            };
            let h = usize::from(lay.holes);
            let m = usize::from(crate::mirrors(&t.transform));
            for features in ground {
                passes.lit_for(lay.holes, m).start(features);
                if prepass {
                    passes.prepass[h][m].start(features);
                }
            }
            passes.corners.start();
            self.far.pipeline.start();
            if t.cast_shadows {
                passes.shadow[h].start();
            }
            // TerrainDraw waits on the corner and far-bake kernels. The
            // first display can cull stamps from their CPU bounds already.
            if cfg!(target_arch = "wasm32") && stamp_views.is_empty() {
                continue;
            }
            let mut stamps = [[false; 2]; 2];
            let mut stamp_shadow = false;
            for stamp in scene
                .world
                .terrain_stamps
                .iter()
                .filter(|s| s.terrain == index)
            {
                // One outside the view can throw its shadow into it.
                stamp_shadow |= stamp.cast_shadows;
                if cfg!(target_arch = "wasm32") {
                    let Some((lo, hi)) = scene.mesh(stamp.mesh).and_then(|mesh| mesh.bounds())
                    else {
                        continue;
                    };
                    let (center, radius) = world_sphere(stamp.transform, lo, hi);
                    if !stamp_views
                        .iter()
                        .any(|view| view.intersects_sphere(center, radius))
                    {
                        continue;
                    }
                }
                let m = usize::from(crate::mirrors(&stamp.transform));
                stamps[usize::from(stamp.aged.is_some())][m] = true;
            }
            if stamp_shadow && t.cast_shadows {
                passes.stamp_shadow.start();
            }
            for (a, m) in [(0, 0), (0, 1), (1, 0), (1, 1)] {
                if !stamps[a][m] {
                    continue;
                }
                passes.stamp_lit[a][m].start(ground[0]);
                if prepass {
                    passes.stamp_prepass[a][m].start(ground[0]);
                }
            }
        }
    }

    /// Whether some of what [`Self::start_passes`] asked for is not made yet.
    pub(crate) fn compiling(&self, scene: &crate::RenderScene) -> bool {
        let p = &self.passes;
        let mut lit = (p.lit.iter().flatten())
            .chain(p.stamp_lit.iter().flatten())
            .chain([&p.seam]);
        let mut prepass = p
            .prepass
            .iter()
            .flatten()
            .chain(p.stamp_prepass.iter().flatten());
        lit.any(|v| v.compiling(self.features))
            || prepass.any(|v| v.compiling(self.features))
            || self.seam.compiling()
            || p.corners.poll().is_none()
            || self.far.pipeline.poll().is_none()
            || scene.world.terrains.iter().any(|t| {
                let holes = scene
                    .terrain_layout(t.terrain)
                    .map(|l| usize::from(l.holes));
                t.cast_shadows && holes.is_some_and(|h| p.shadow[h].poll().is_none())
            })
    }

    /// Makes one of its pipelines no frame used yet (Renderer::warm).
    pub(crate) fn warm(&self, full: bool) -> bool {
        let p = &self.passes;
        let mut lit = (p.lit.iter().flatten()).chain(p.stamp_lit.iter().flatten());
        let mut prepass = (p.prepass.iter().flatten()).chain(p.stamp_prepass.iter().flatten());
        (full
            && (lit.any(|v| v.warm_used(self.features))
                || prepass.any(|v| v.warm_used(self.features))))
            || crate::deferred::warm_one(&[&p.corners, &self.far.pipeline])
    }

    pub(crate) fn passes(&self) -> &TerrainPasses {
        &self.passes
    }

    /// The index buffer (bound by the passes that draw terrain).
    pub(crate) fn index_buffer(&self) -> Option<&wgpu::Buffer> {
        self.indices.as_ref().map(|(b, _)| b)
    }

    /// The world bounds of the terrains drawn this frame (centre, radius),
    /// for the shadow fit.
    pub(crate) fn bounds(&self, scene: &crate::RenderScene) -> Vec<(Vec3, f32)> {
        scene
            .world
            .terrains
            .iter()
            .filter_map(|t| {
                let d = self.datas.get(t.terrain.index())?.as_ref()?;
                let s = d.layout.size;
                let lo = Vec3::new(-s.x * 0.5, d.range.0, -s.y * 0.5);
                let hi = Vec3::new(s.x * 0.5, d.range.1, s.y * 0.5);
                Some(world_sphere(t.transform, lo, hi))
            })
            .collect()
    }
}

impl GroundGpu for TerrainRenderer {
    fn group_layout(&self) -> Option<&wgpu::BindGroupLayout> {
        Some(&self.layout)
    }

    fn level0_slots(&self, data: usize, tiles: &[u32]) -> Option<Vec<usize>> {
        let d = self.datas.get(data)?.as_ref()?;
        tiles
            .iter()
            .map(|t| {
                let st = d.slots[*d.by_tile.get(t)?].as_ref()?;
                Some(st.data.ground())
            })
            .collect()
    }

    fn full(&self, data: usize) -> Option<u32> {
        let d = self.datas.get(data)?.as_ref()?;
        let held = d.by_tile.len() as u32;
        (held >= d.capacity && held < d.layout.tile_count()).then_some(held)
    }

    fn heights_in(&self, data: usize, lo: [u32; 2], hi: [u32; 2]) -> Option<(f32, f32)> {
        let d = self.datas.get(data)?.as_ref()?;
        let tile = d.layout.tile;
        let (nx, nz) = d.layout.tiles(0);
        let stride = d.layout.heights_side();
        let (mut low, mut high) = (f32::MAX, f32::MIN);
        for z in (lo[1] / tile).min(nz - 1)..=(hi[1] / tile).min(nz - 1) {
            for x in (lo[0] / tile).min(nx - 1)..=(hi[0] / tile).min(nx - 1) {
                let index = d.layout.index(0, x, z);
                let slot = d.slots[*d.by_tile.get(&index)?].as_ref()?;
                // One border sample precedes the tile on both axes.
                let start = lo[0].saturating_sub(x * tile) + 1;
                let end = (hi[0] - x * tile).min(tile) + 1;
                for row in lo[1].saturating_sub(z * tile)..=(hi[1] - z * tile).min(tile) {
                    let at = (row + 1) * stride;
                    for &h in &slot.data.heights[(at + start) as usize..=(at + end) as usize] {
                        low = low.min(h);
                        high = high.max(h);
                    }
                }
            }
        }
        // And what is laid over them.
        if let Some(laid) = &d.laid {
            for h in (lo[1]..=hi[1])
                .flat_map(|r| (lo[0]..=hi[0]).filter_map(move |c| laid.sample(c, r)))
                .map(|[h, _]| h)
            {
                low = low.min(h);
                high = high.max(h);
            }
        }
        Some((low, high))
    }

    fn extent_of(&self, data: usize) -> Option<(Vec2, (f32, f32))> {
        let d = self.datas.get(data)?.as_ref()?;
        let (lo, hi) = d.laid.as_ref().map_or(d.range, |l| l.range());
        Some((d.layout.size, (d.range.0.min(lo), d.range.1.max(hi))))
    }

    fn layout_of(&self, data: usize) -> Option<crate::terrain_tiles::TerrainLayout> {
        Some(self.datas.get(data)?.as_ref()?.layout)
    }
}

impl GroundDraw for TerrainDraw {
    fn group(&self) -> &wgpu::BindGroup {
        &self.group
    }

    fn terrain(&self) -> usize {
        self.terrain
    }

    fn content(&self) -> u64 {
        self.content
    }
}
