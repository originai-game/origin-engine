//! The world's prepared draws: the terrains (new or edited data uploaded,
//! this frame's clipmap levels and their pipeline variants), the scattered
//! copies' chunks, and the grass fields over the drawn terrains, in that
//! order.

use super::*;
use crate::ground::GroundGpu;

pub(super) struct PrepareWorldInputs<'a> {
    pub scene: &'a RenderScene,
    pub camera: &'a Camera,
    pub cam: &'a frame::CameraFrame,
    pub view_frustum: &'a Frustum,
    pub prepass: bool,
    pub crowd_frame: &'a crate::crowd::CrowdFrame,
    pub cpu_cards: &'a (Vec<(u32, u32, u32)>, Vec<crate::skin::SkinnedInstanceGpu>),
}

pub(super) struct PrepareWorldOutputs {
    pub prev_view_proj: Mat4,
    pub terrain_draws: Vec<terrain::TerrainDraw>,
    pub terrain_casters: bool,
    pub scatter_batches: scatter::ScatterBatches,
    pub grass_frame: blades::GrassFrame,
    pub cover_frame: crate::systems::cover::field::CoverFieldFrame,
}

impl Renderer {
    /// Prepares the frame's terrains, scattered copies and grass.
    #[allow(clippy::too_many_lines)]
    pub(super) fn prepare_world(
        &mut self,
        PrepareWorldInputs {
            scene,
            camera,
            cam,
            view_frustum,
            prepass,
            crowd_frame,
            cpu_cards,
        }: PrepareWorldInputs<'_>,
    ) -> Result<PrepareWorldOutputs, RenderError> {
        // Terrains: new or edited data uploaded, this frame's clipmap levels.
        let motion = scene.frame.motion_camera.map(|c| {
            frame::camera_frame(&c, self.width as f32 / self.height as f32, Vec2::ZERO).view_proj
        });
        let prev_view_proj = match motion.or(self.history.prev_view_proj) {
            Some(vp) if !scene.frame.camera_cut => vp,
            _ => cam.view_proj,
        };
        let card_inputs = Self::crowd_card_inputs(crowd_frame, &cpu_cards.0);
        self.make_world(scene, !card_inputs.is_empty());
        // The cover field's size before the terrains bind it.
        self.world.cover_field.resize(&self.device, scene);
        let textures = &self.cache.textures;
        let revisions = &self.cache.texture_revisions;
        let terrain_draws = match self.world.terrain.get_mut() {
            Some(terrain) => terrain.prepare(
                &self.device,
                &self.queue,
                scene,
                camera.position,
                camera.far,
                self.height,
                cam.view_proj,
                prev_view_proj,
                |h| {
                    let gpu = textures.get(h.index())?;
                    Some((&gpu.view, *revisions.get(h.index())?, gpu.normal_ra))
                },
            )?,
            _ => Vec::new(),
        };
        let terrain_casters = terrain_draws.iter().any(|d| d.cast_shadows);
        // The variants the prepare made (holes), and stamps.
        for d in &terrain_draws {
            d.passes.start(
                d.features,
                d.mirrored,
                prepass,
                d.cast_shadows,
                !d.stamps.is_empty(),
            );
        }
        // Scattered copies: the chunks this frame needs built, what to draw.
        let ground: &dyn GroundGpu = match self.world.terrain.get() {
            Some(t) => t,
            None => &NoGround,
        };
        // The canopy each cover holds: the covers after it, the blades and
        // the cover field grow by it.
        let canopies = self.world.cover_field.canopies(scene);
        let scatter_batches = match self.world.scatter.get_mut() {
            Some(scatter) => {
                let materials = &self.cache.materials;
                let meshes = &self.cache.meshes;
                scatter.prepare(
                    &self.device,
                    &self.queue,
                    scene,
                    camera.position,
                    (cam.view_proj, self.height, scene.objects.lod_bias),
                    prev_view_proj,
                    (self.world.wind_field.lean_cap(), self.world.trample.grid()),
                    |m| materials.get(m).map(|g| (g.side, g.occluder)),
                    |m| {
                        meshes.get(m).filter(|g| g.index_count > 0).map(|g| {
                            let (r, top) = g
                                .bounds
                                .map_or((1.0, 1.0), |(c, e)| (c.length() + e.length(), c.y + e.y));
                            (r, top, g.index_count)
                        })
                    },
                    |m| materials.get(m).and_then(|g| g.shader),
                    |sh| scene.shaders()[sh].hooks_wgsl(),
                    (&card_inputs, &cpu_cards.1),
                    (ground, &terrain_draws),
                    &canopies,
                )
            }
            _ => scatter::ScatterBatches::default(),
        };
        // The cover field over the drawn terrains (cover/field.rs), its
        // covers' copies reaching as far as the scatter's (the same focal).
        let cover_frame = self.world.cover_field.prepare(
            &self.device,
            &self.queue,
            scene,
            camera.position,
            crate::scatter_cull::lod_distance(cam.view_proj, self.height),
            ground,
            &terrain_draws,
            &|h| {
                let gpu = textures.get(h.index())?;
                Some((&gpu.view, *revisions.get(h.index())?))
            },
        );
        // Grass: this frame's fields planned over the drawn terrains (blades.rs).
        let grass_frame = match (self.world.grass.get_mut(), self.world.terrain.get()) {
            (Some(grass), Some(terrain)) => grass.prepare(
                &self.device,
                &self.queue,
                scene,
                terrain,
                &terrain_draws,
                blades::GrassView {
                    camera: camera.position,
                    frame: cam,
                    prev_view_proj,
                    height: self.height,
                    wind: crate::foliage::foliage_winds(
                        scene,
                        self.history.previous_wind,
                        self.world.wind_field.grids(),
                    )
                    .1
                    .map(|w| w.field),
                    trample: self.world.trample.grid(),
                    probes: &self.lights.field.buffer,
                    moments: &self.lights.field.moments.view,
                },
                view_frustum,
                &|h| textures.get(h.index()).map(|t| &t.view),
                &canopies,
            ),
            _ => blades::GrassFrame::default(),
        };
        Ok(PrepareWorldOutputs {
            prev_view_proj,
            terrain_draws,
            terrain_casters,
            scatter_batches,
            grass_frame,
            cover_frame,
        })
    }
}

/// The ground of a frame that draws no terrain, for what grows on one: none.
struct NoGround;

impl GroundGpu for NoGround {
    fn group_layout(&self) -> Option<&wgpu::BindGroupLayout> {
        None
    }

    fn level0_slots(&self, _data: usize, _tiles: &[u32]) -> Option<Vec<usize>> {
        None
    }

    fn extent_of(&self, _data: usize) -> Option<(Vec2, (f32, f32))> {
        None
    }

    fn layout_of(&self, _data: usize) -> Option<crate::terrain_tiles::TerrainLayout> {
        None
    }
}

impl Renderer {
    /// Makes the 3D world's renderers this frame draws with ([`OnDemand`]):
    /// the terrain with a terrain, the scattered copies with a scatter, a
    /// model impostor or a crowd's cards (`cards`), the grass with a grass
    /// field on a terrain, the water with a water and the 3D fluids with
    /// one; each at the frame's sample count and features.
    pub(super) fn make_world(&mut self, scene: &RenderScene, cards: bool) {
        let samples = self.samples;
        let features = self.frame_features;
        let capturing = self.capturing;
        if !scene.world.terrains.is_empty() {
            let (t, made) = self.world.terrain.make();
            if made {
                t.set_samples(samples);
                t.features = features;
                t.settled = capturing;
            }
        }
        if !scene.world.scatters.is_empty() || !scene.objects.impostors.is_empty() || cards {
            let (s, made) = self.world.scatter.make();
            if made {
                s.set_samples(samples);
                s.features = features;
            }
        }
        if !scene.world.grass.is_empty() && !scene.world.terrains.is_empty() {
            let (g, made) = self.world.grass.make();
            g.set_filter(features);
            if made {
                g.set_samples(samples);
            }
        }
        if !scene.world.water.is_empty() {
            let (w, made) = self.world.water.make();
            w.set_filter(features.filter_index());
            if made {
                w.set_samples(samples);
            }
        }
        if scene
            .world
            .fluids_3d
            .iter()
            .any(|f| !f.particles.is_empty() || f.visual.is_some())
        {
            let (f, made) = self.world.fluid3d.make();
            f.set_filter(features.filter_index());
            if made {
                f.set_samples(samples);
            }
        }
    }
}
