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
pub(crate) use far::{FarAlbedo, FarBake, FarBaker, encode_far};
pub(crate) use pack::TERRAIN_PACK_WGSL;
pub(super) use pack::{LayerMaps, LayerPacker, MapsKey};
pub(crate) use prepare::*;

impl TerrainPasses {
    // A single-sampled prepass writes the same invariant positions as the
    // lit pass. GreaterEqual with depth writes therefore also works over it.
    // On WebGPU reuse that pass when a second camera already needs it,
    // keeping the early-depth specialization for main-only scenes.
    pub(super) fn over(&self, m: usize) -> bool {
        !cfg!(target_arch = "wasm32")
            || crate::deferred::waits()
            || self.lit_over[m].each().any(|v| v.cell().asked())
            || !self.lit[m].each().any(|v| v.cell().asked())
    }
}

impl TerrainRenderer {
    /// Draw the lit pass into a target of `samples` per pixel from now on
    /// (the hole test's passes, made later, too).
    pub(crate) fn set_samples(&mut self, samples: u32) {
        self.samples = samples;
        let all = std::iter::once(&self.passes).chain(&self.holed);
        for passes in all {
            let lit = passes.lit.iter().chain(&passes.stamp_lit);
            let over = passes.lit_over.iter().chain(&passes.stamp_lit_over);
            for lit in lit.chain(over) {
                for lit in lit.each() {
                    lit.set_samples(samples);
                }
            }
        }
    }

    // On mixed web scenes share the hole-capable passes for each winding.
    // terrain_hole_from also checks params.z, so a solid terrain never reads
    // the mask. Solid-only views keep their discard-free specialization.
    fn shared_holes(scene: &crate::RenderScene) -> [bool; 2] {
        let mut holes = [false; 2];
        if cfg!(target_arch = "wasm32")
            && scene.world.terrains.len() > 1
            && !crate::deferred::waits()
            && !scene.frame.prepare_scripted
        {
            for t in &scene.world.terrains {
                if t.visible && scene.terrain_layout(t.terrain).is_some_and(|l| l.holes) {
                    holes[usize::from(crate::mirrors(&t.transform))] = true;
                }
            }
        }
        holes
    }

    /// Start the frame's longest compiles before tile upload. The GPU cache
    /// still describes the previous frame; the scene already knows the holes.
    pub(crate) fn start_passes(
        &mut self,
        device: &wgpu::Device,
        scene: &crate::RenderScene,
        prepass: bool,
        secondary: bool,
        stamp_views: &[crate::frame::Frustum],
    ) {
        use crate::deferred::Start;
        let features = self.features;
        let shared = crate::post::shares_prepass_depth(prepass, self.samples);
        let holes = Self::shared_holes(scene);
        for (index, t) in scene.world.terrains.iter().enumerate() {
            if !t.visible {
                continue;
            }
            let Some(layout) = scene.terrain_layout(t.terrain) else {
                continue;
            };
            let m = usize::from(crate::mirrors(&t.transform));
            let passes = if layout.holes || holes[m] {
                self.holed_passes(device)
            } else {
                &self.passes
            };
            // Secondary cameras never reuse the main camera's prepass depth.
            if !shared || secondary || !passes.over(m) {
                passes.lit[m].start(features);
            }
            let over = shared && passes.over(m);
            if over {
                passes.lit_over[m].start(features);
            }
            if prepass {
                passes.prepass[m].start(features);
            }
            passes.corners.start();
            if t.cast_shadows {
                passes.shadow.start();
            }
            // TerrainDraw waits on the corner and far-bake kernels. The
            // first display can cull stamps from their CPU bounds already.
            if cfg!(target_arch = "wasm32") && stamp_views.is_empty() {
                continue;
            }
            let mut stamps = [false; 2];
            let mut stamp_shadow = false;
            for stamp in scene
                .world
                .terrain_stamps
                .iter()
                .filter(|s| s.terrain == index)
            {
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
                } else {
                    stamp_shadow |= stamp.cast_shadows;
                }
                stamps[usize::from(crate::mirrors(&stamp.transform))] = true;
            }
            if stamp_shadow && t.cast_shadows {
                passes.stamp_shadow.start();
            }
            for (m, present) in stamps.into_iter().enumerate() {
                if !present {
                    continue;
                }
                if !over || secondary {
                    passes.stamp_lit[m].start(features);
                }
                if over {
                    passes.stamp_lit_over[m].start(features);
                }
                if prepass {
                    passes.stamp_prepass[m].start(features);
                }
            }
        }
    }

    /// Makes one of its pipelines no frame used yet (Renderer::warm).
    pub(crate) fn warm(&self) -> bool {
        let p = &self.passes;
        crate::deferred::warm_one(&[
            p.lit[0].full(),
            p.prepass[0].full(),
            &*p.shadow,
            &*p.corners,
            &*self.far.pipeline,
        ])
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
                Some(Arc::as_ptr(&st.data) as usize)
            })
            .collect()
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
        Some((low, high))
    }

    fn extent_of(&self, data: usize) -> Option<(Vec2, (f32, f32))> {
        let d = self.datas.get(data)?.as_ref()?;
        Some((d.layout.size, d.range))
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
