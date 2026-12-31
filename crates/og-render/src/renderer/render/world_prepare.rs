//! The world's prepared draws: the terrains (new or edited data uploaded,
//! this frame's clipmap levels and their pipeline variants), the scattered
//! copies' chunks, and the grass fields over the drawn terrains, in that
//! order.

use super::*;
use crate::ground::GroundGpu;

pub(super) struct PrepareWorldInputs<'a> {
    pub scene: &'a RenderScene,
    pub prepass: bool,
    pub secondary: bool,
    pub probes: &'a probes::ProbeFrame,
    pub camera: &'a Camera,
    pub cam: &'a frame::CameraFrame,
    pub view_frustum: &'a Frustum,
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
            prepass,
            secondary,
            probes,
            camera,
            cam,
            view_frustum,
            crowd_frame,
            cpu_cards,
        }: PrepareWorldInputs<'_>,
    ) -> Result<PrepareWorldOutputs, RenderError> {
        // Terrains: new or edited data uploaded, this frame's clipmap levels.
        let motion = scene.frame.motion_camera.map(|c| {
            frame::camera_frame(&c, self.width as f32 / self.height as f32, Vec2::ZERO).view_proj
        });
        let prev_view_proj = match motion.or(self.temporal.history.prev_view_proj) {
            Some(vp) if !scene.frame.camera_cut => vp,
            _ => cam.view_proj,
        };
        let card_inputs = Self::crowd_card_inputs(crowd_frame, &cpu_cards.0);
        self.make_world(scene, !card_inputs.is_empty());
        self.prepare_mesh_snow(scene, camera.position);
        // The cover field's size before the terrains bind it.
        self.world.cover_field.resize(&self.device, scene);
        self.world.ground_made = self.start_ground(scene, prepass);
        let textures = &self.rw.cache.textures;
        let revisions = &self.rw.cache.texture_revisions;
        let terrain_draws = match self.world.terrain.get_mut() {
            Some(terrain) => terrain.prepare(
                &self.device,
                &self.queue,
                &mut self.mips,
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
        // Scattered copies: the chunks this frame needs built, what to draw.
        let ground: &dyn GroundGpu = match self.world.terrain.get() {
            Some(t) => t,
            None => &NoGround,
        };
        // The canopy each cover holds: the covers after it, the blades and
        // the cover field grow by it.
        let canopies = self.world.cover_field.canopies(scene);
        let withholds = self.withholds();
        let awaited = if withholds {
            self.textures_awaited(scene)
        } else {
            Default::default()
        };
        let scatter_batches = match self.world.scatter.get_mut() {
            Some(scatter) => {
                let materials = &self.rw.cache.materials;
                let meshes = &self.rw.cache.meshes;
                scatter.prepare(
                    &self.device,
                    &self.queue,
                    scene,
                    probes,
                    camera.position,
                    (cam.view_proj, self.height, scene.objects.lod_bias),
                    prev_view_proj,
                    (self.world.wind_field.lean_cap(), self.world.trample.grid()),
                    |m| materials.get(m).map(|g| (g.side, g.occluder)),
                    |m| meshes.get(m).filter(|g| g.index_count > 0),
                    |mesh, material| {
                        meshes[mesh.index()].revision != crate::DEFERRED_REVISION
                            && (awaited.is_empty()
                                || scene.standard_material(material).is_none_or(|m| {
                                    (m.textures().iter())
                                        .chain(&m.physical_textures())
                                        .chain(&m.relief_textures())
                                        .flatten()
                                        .all(|t| !awaited.contains(t))
                                }))
                    },
                    |m| materials.get(m).and_then(|g| g.shader),
                    |sh| scene.shaders()[sh].hooks_wgsl(),
                    (&card_inputs, &cpu_cards.1),
                    (ground, &terrain_draws),
                    &canopies,
                    (prepass, secondary),
                    withholds,
                    self.capturing,
                )
            }
            _ => scatter::ScatterBatches::default(),
        };
        let uploaded = |h: crate::TextureHandle| {
            let gpu = textures.get(h.index())?;
            Some((&gpu.view, *revisions.get(h.index())?))
        };
        // The cover field over the drawn terrains (cover/field.rs), its
        // covers' copies reaching as far as the scatter's (the same focal).
        let cover_frame = self.world.cover_field.prepare(
            &self.device,
            &self.queue,
            scene,
            camera.position,
            crate::lod::pixel_distance(cam.view_proj, self.height),
            ground,
            &terrain_draws,
            &uploaded,
            &canopies,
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
                        self.temporal.history.previous_wind,
                        self.world.wind_field.grids(),
                    )
                    .1
                    .map(|w| w.field),
                    trample: self.world.trample.grid(),
                    probes: &self.lights.field.buffer,
                    moments: &self.lights.field.moments.view,
                    field_revision: self.lights.field.revision(),
                    has_probes: self.lights.field.has_probes(),
                },
                view_frustum,
                &uploaded,
                &canopies,
                withholds.then_some(prepass),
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
    /// Asks for the pipelines of the scene's terrains and of what grows on
    /// them, from the frame a terrain joins the scene: they compile while its
    /// tiles are made (it is not visible until then), so it is drawn whole at
    /// once. True once they are made ([`crate::FrameStats::ground_made`]).
    fn start_ground(&mut self, scene: &RenderScene, prepass: bool) -> bool {
        if scene.world.terrains.is_empty() {
            return false;
        }
        let depth = prepass || self.terrain_depth();
        let Some(terrain) = self.world.terrain.get_mut() else {
            return true;
        };
        terrain.features = self.frame_features;
        terrain.start_passes(scene, depth, &[]);
        let ground = !terrain.compiling(scene);
        self.start_cover(scene, prepass);
        ground
            && !self.world.cover_field.compiling()
            && !(self.world.scatter.get()).is_some_and(|s| s.placement_compiling())
            && !(self.world.grass.get()).is_some_and(|g| g.compiling(prepass))
    }

    /// Whether terrains lay their depth in the prepass whatever else does.
    pub(crate) fn terrain_depth(&self) -> bool {
        crate::post::shares_prepass_depth(self.info.caps.contains(crate::Caps::MRT), self.samples)
    }

    /// Asks for the pipelines of what grows on the scene's terrains.
    pub(super) fn start_cover(&mut self, scene: &RenderScene, prepass: bool) {
        use crate::ground::GroundGpu;
        if scene.world.terrains.is_empty() {
            return;
        }
        let Some(layout) = self.world.terrain.get().and_then(GroundGpu::group_layout) else {
            return;
        };
        self.world.cover_field.start(&self.device, layout);
        if let Some(scatter) = self.world.scatter.get_mut() {
            scatter.start_placement(&self.device, scene, layout);
        }
        if let Some(grass) = self.world.grass.get_mut()
            && (scene.world.grass.iter())
                .any(|g| g.grass.usable() && g.terrain < scene.world.terrains.len())
        {
            grass.start_fill(&self.device, layout);
            grass.start_draw(&self.device, prepass);
        }
    }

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
