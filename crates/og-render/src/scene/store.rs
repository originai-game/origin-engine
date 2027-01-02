//! Scene resource storage and mutation.

use super::*;

mod colors;
mod effects;
mod environment_maps;
mod materials;
mod meshes;
mod terrain;
mod textures;

impl Default for RenderScene {
    fn default() -> Self {
        Self::new()
    }
}

/// What og-bundle adds a cooked model through: the scene's own methods.
impl SceneResources for RenderScene {
    fn add_texture_source(&mut self, source: TextureSource) -> TextureHandle {
        RenderScene::add_texture_source(self, source)
    }
    fn set_texture_filter(&mut self, texture: TextureHandle, filter: TextureFilter) -> bool {
        RenderScene::set_texture_filter(self, texture, filter)
    }
    fn add_material(&mut self, material: Material) -> MaterialHandle {
        RenderScene::add_material(self, material)
    }
    fn add_standard_material(&mut self, material: StandardMaterial) -> MaterialHandle {
        RenderScene::add_standard_material(self, material)
    }
    fn standard_material(&self, handle: MaterialHandle) -> Option<&StandardMaterial> {
        RenderScene::standard_material(self, handle)
    }
    fn alias_material_when_alike(&mut self, copy: MaterialHandle, of: MaterialHandle) -> bool {
        RenderScene::alias_material_when_alike(self, copy, of)
    }
    fn add_mesh(&mut self, mesh: MeshData) -> MeshHandle {
        RenderScene::add_mesh(self, mesh)
    }
    fn mesh(&self, handle: MeshHandle) -> Option<&MeshData> {
        RenderScene::mesh(self, handle)
    }
    fn mesh_foliage(&self, handle: MeshHandle) -> Option<&crate::meshlet::MeshFoliage> {
        RenderScene::mesh_foliage(self, handle)
    }
    fn set_mesh_clusters(
        &mut self,
        handle: MeshHandle,
        clusters: Option<crate::meshlet::MeshClusters>,
    ) -> bool {
        RenderScene::set_mesh_clusters(self, handle, clusters)
    }
    fn set_mesh_foliage(
        &mut self,
        handle: MeshHandle,
        foliage: Option<crate::meshlet::MeshFoliage>,
    ) -> bool {
        RenderScene::set_mesh_foliage(self, handle, foliage)
    }
    fn add_instance(&mut self, mesh: MeshHandle, material: MaterialHandle, transform: Mat4) {
        RenderScene::add_instance(self, mesh, material, transform)
    }
}

impl RenderScene {
    /// Whether the renderer captures the sky as it draws it into the
    /// image-based light (the live sky, `sky_capture.rs`): the per-pixel
    /// procedural sky with no environment map lighting the scene. Its
    /// clouds are then in that light already ([`crate::Clouds::light_scene`]).
    pub fn sky_captured(&self) -> bool {
        self.lighting.environment_map.is_none()
            && matches!(self.lighting.background(), Background::Procedural)
    }

    pub fn new() -> Self {
        RenderScene {
            id: NEXT_SCENE_ID.fetch_add(1, Ordering::Relaxed),
            meshes: Vec::new(),
            mesh_revisions: Vec::new(),
            mesh_encodings: Vec::new(),
            mesh_clusters: Vec::new(),
            mesh_foliage: Vec::new(),
            mesh_traced: Vec::new(),
            mesh_joins: Vec::new(),
            foliage_serial: 0,
            mesh_surfaces: Vec::new(),
            mesh_visual: Vec::new(),
            mesh_strands: Vec::new(),
            objects: SceneObjects {
                prepare: Vec::new(),
                prepare_local_lights: false,
                prepare_area_lights: false,
                prepare_debris: false,
                instances: Vec::new(),
                instance_keys: Vec::new(),
                instance_layers: Vec::new(),
                instance_levels: Vec::new(),
                worn: Vec::new(),
                previous_transforms: Vec::new(),
                kept: Default::default(),
                dirty_instances: Vec::new(),
                static_count: 0,
                skinned_instances: Vec::new(),
                skinned_keys: Vec::new(),
                skinned_layers: Vec::new(),
                joint_palettes: Vec::new(),
                previous_joint_palettes: Vec::new(),
                previous_morph_weights: Vec::new(),
                baked_clips: Vec::new(),
                crowds: Vec::new(),
                deformed_vertices: Vec::new(),
                previous_deformed_vertices: Vec::new(),
                impostors: Vec::new(),
                meshlets: true,
                lod_bias: 1.0,
                visibility_buffer: true,
                cloth_subdivisions: 0,
                debris: Vec::new(),
            },
            textures: Vec::new(),
            texture_revisions: Vec::new(),
            texture_added: Vec::new(),
            materials: Vec::new(),
            material_shaders: Vec::new(),
            shaders: Vec::new(),
            material_revisions: Vec::new(),
            material_serial: 0,
            drawable_serial: 0,
            material_aliases: Vec::new(),
            material_copies: Vec::new(),
            frame: SceneFrame {
                tick: 0,
                tick_rate: 60.0,
                interpolation: None,
                frame_dt_s: 0.0,
                camera: Camera::default(),
                camera_cut: false,
                unseen: false,
                loading: false,
                cover: None,
                arriving: false,
                waiting: false,
                awaited: false,
                probes_wait: false,
                motion_camera: None,
                camera_layers: 1,
                sightlines: [[0.0; 4]; 3],
                plate: None,
                plate_over: None,
                views: Vec::new(),
                origin: glam::Vec3::ZERO,
                debug: DebugView::None,
                quality: crate::RenderQuality::default(),
                shake: CameraShake::default(),
                css_height: 0.0,
                reference: false,
                display: false,
                prepare_scripted: false,
            },
            lighting: SceneLighting {
                light: DirectionalLight::default(),
                lights: Vec::new(),
                light_cutoff: 0.0005,
                light_cookies: Vec::new(),
                baked: crate::BakedLighting::default(),
                live_regions: Vec::new(),
                reflection_probes: Vec::new(),
                environment: Environment::default(),
                environment_map: None,
            },
            look: SceneLook {
                post: PostEffects::default(),
                stylise: crate::Stylise::default(),
                posts: Vec::new(),
                post_params: Vec::new(),
                custom_post: Vec::new(),
                color_filter: None,
                fog_of_war: None,
                range_limit: Default::default(),
            },
            sprite: SceneSprites {
                grid: 0.0,
                sprites: Vec::new(),
                texts: Vec::new(),
                sprite_order: Vec::new(),
                text_outlines: Vec::new(),
                tile_layers: Vec::new(),
                sprite_arrays: Vec::new(),
                sprite_shadows: Vec::new(),
                sprite_outlines: Vec::new(),
                sprite_shading: Vec::new(),
                sprite_layers: Vec::new(),
                sprite_light_masks: Vec::new(),
                sprite_facing: Vec::new(),
                text_facing: Vec::new(),
                sprite_fx: Vec::new(),
                sprite_meshes: Vec::new(),
                lighting_2d: None,
                lights_2d: Vec::new(),
                occluders_2d: Vec::new(),
                water_2d: Vec::new(),
                metaballs: Vec::new(),
            },
            skins: Vec::new(),
            morphs: Vec::new(),
            emitters: Vec::new(),
            effect_materials: Vec::new(),
            luts: Vec::new(),
            lut_revisions: Vec::new(),
            palettes: Vec::new(),
            conformed: Vec::new(),
            conformed_revision: 0,
            palette_revisions: Vec::new(),
            environment_maps: Vec::new(),
            environment_map_revisions: Vec::new(),
            environment_equirects: Vec::new(),
            texture_arrays: Vec::new(),
            texture_array_revisions: Vec::new(),
            texture_array_filters: Vec::new(),
            trail_styles: Vec::new(),
            terrain_data: Vec::new(),
            terrain_revisions: Vec::new(),
            terrain_edits: Vec::new(),
            terrain_traced: Vec::new(),
            effects: SceneEffects {
                particles: Vec::new(),
                particle_surfaces: Default::default(),
                particle_history: Default::default(),
                hosted_particles: Vec::new(),
                particle_layers: Vec::new(),
                prepare_trails: false,
                trails: Vec::new(),
                trail_layers: Vec::new(),
                ribbons: Vec::new(),
                beams: Vec::new(),
                effect_meshes: Vec::new(),
                lines: Vec::new(),
                line_layers: Vec::new(),
                points: Vec::new(),
                point_layers: Vec::new(),
                decals: Vec::new(),
            },
            ui: SceneUi {
                overlay: None,
                paint: Default::default(),
                glyphs: Default::default(),
                ui_materials: Vec::new(),
            },
            world: SceneWorld {
                water: Vec::new(),
                terrains: Vec::new(),
                terrain_stamps: Vec::new(),
                scatters: Vec::new(),
                instance_sets: Default::default(),
                sheds: Vec::new(),
                leaf_falls: Vec::new(),
                ground_marks: Vec::new(),
                raised: Vec::new(),
                scatter_clearings: Vec::new(),
                grass: Vec::new(),
                fluids_3d: Vec::new(),
                colliders: Vec::new(),
                collider_motion: Vec::new(),
                force_fields: Default::default(),
            },
            atmosphere: SceneAtmosphere {
                fog: None,
                fog_volumes: Vec::new(),
                clouds: None,
                aurora: None,
                surface_weather: None,
                falling: None,
                weather_ahead: None,
                blown: None,
                lightning: false,
                wind: None,
                wind_drift: Default::default(),
                leaves: None,
                shade: glam::Vec2::Y,
                window_light: glam::Vec3::ZERO,
                wind_motors: Vec::new(),
                grass_pushers: Vec::new(),
            },
            texture_filters: Vec::new(),
            texture_filter_serial: 0,
            texture_orientations: Vec::new(),
            texture_sizes: Default::default(),
            texture_normals: Vec::new(),
            paletted: std::collections::HashMap::new(),
            mesh_slots: Slots::default(),
            texture_slots: Slots::default(),
            stream_frames: Default::default(),
            stream_serial: 0,
            #[cfg(target_arch = "wasm32")]
            stream_external: Default::default(),
            #[cfg(target_arch = "wasm32")]
            stream_packed: Default::default(),
            material_slots: Slots::default(),
            environment_map_slots: Slots::default(),
            texture_array_slots: Slots::default(),
            palette_slots: Slots::default(),
            lut_slots: Slots::default(),
        }
    }

    /// Adds one sprite (the same as pushing onto [`RenderScene::sprites`]).
    pub fn add_sprite(&mut self, sprite: Sprite) {
        self.sprite.sprites.push(sprite);
    }

    /// Every per-frame reference to a removed mesh, material, texture,
    /// environment map, texture array, palette or LUT: instances,
    /// skinned instances, sprites (and the arrays they draw from), texts,
    /// the overlay's, the environment map, the colour grading's LUT and the
    /// Monotonic removal counter across every removable resource slot kind.
    pub(crate) fn removal_serial(&self) -> u64 {
        self.mesh_slots
            .removals
            .wrapping_add(self.texture_slots.removals)
            .wrapping_add(self.material_slots.removals)
            .wrapping_add(self.environment_map_slots.removals)
            .wrapping_add(self.texture_array_slots.removals)
            .wrapping_add(self.palette_slots.removals)
            .wrapping_add(self.lut_slots.removals)
    }

    /// stylisation's palette (nothing to look at until something was
    /// removed). Instances in `0..vouched` not listed in `dirty` are skipped
    /// when the caller verified they were already checked at the same
    /// [`Self::removal_serial`].
    pub(crate) fn stale_handle(&self, vouched: usize, dirty: &[u32]) -> Option<String> {
        let (m, t, mat) = (&self.mesh_slots, &self.texture_slots, &self.material_slots);
        if !(m.any_removed
            || t.any_removed
            || mat.any_removed
            || self.environment_map_slots.any_removed
            || self.texture_array_slots.any_removed
            || self.palette_slots.any_removed
            || self.lut_slots.any_removed)
        {
            return None;
        }
        if let Some(e) = self.lighting.environment_map
            && !self.contains_environment_map(e.map)
        {
            return Some(format!("the environment map {} was removed", e.map.index()));
        }
        if let Some(g) = self.look.post.color_grading
            && !self.contains_lut(g.lut)
        {
            return Some(format!(
                "the colour grading's lut {} was removed",
                g.lut.index()
            ));
        }
        if let Some(p) = self.look.stylise.quantize.and_then(|q| q.palette)
            && !self.contains_palette(p)
        {
            return Some(format!(
                "the stylisation's palette {} was removed",
                p.index()
            ));
        }
        for s in &self.sprite.sprite_arrays {
            if !self.contains_texture_array(s.array) {
                return Some(format!(
                    "sprite {}: texture array {} was removed",
                    s.sprite,
                    s.array.index()
                ));
            }
        }
        for s in self.ui.overlay.iter().flat_map(|o| &o.sprite_arrays) {
            if !self.contains_texture_array(s.array) {
                return Some(format!(
                    "overlay sprite {}: texture array {} was removed",
                    s.sprite,
                    s.array.index()
                ));
            }
        }
        let n = self.objects.instances.len();
        let vouched = vouched.min(n);
        let check_inst = |k: usize, mesh: MeshHandle, material: MaterialHandle| -> Option<String> {
            if !m.live(mesh.index(), mesh.generation()) {
                return Some(format!("instance {k}: mesh {} was removed", mesh.index()));
            }
            if !mat.live(material.index(), material.generation()) {
                return Some(format!(
                    "instance {k}: material {} was removed",
                    material.index()
                ));
            }
            None
        };
        for &idx in dirty {
            let k = idx as usize;
            if k < vouched {
                let i = &self.objects.instances[k];
                if let Some(err) = check_inst(k, i.mesh, i.material) {
                    return Some(err);
                }
            }
        }
        for (k, i) in self.objects.instances.iter().enumerate().skip(vouched) {
            if let Some(err) = check_inst(k, i.mesh, i.material) {
                return Some(err);
            }
        }
        for (offset, i) in self.objects.skinned_instances.iter().enumerate() {
            if let Some(err) = check_inst(n + offset, i.mesh, i.material) {
                return Some(err);
            }
        }
        let overlay = self.ui.overlay.as_ref();
        let sprites = self
            .sprite
            .sprites
            .iter()
            .chain(overlay.into_iter().flat_map(|o| o.sprites.iter()));
        for (k, s) in sprites.enumerate() {
            if let Some(h) = s.texture
                && !t.live(h.index(), h.generation())
            {
                return Some(format!("sprite {k}: texture {} was removed", h.index()));
            }
        }
        None
    }

    /// The handle of the scene's `index`-th mesh (meshes are numbered in
    /// the order they were added).
    pub fn mesh_handle(&self, index: usize) -> Option<MeshHandle> {
        let generation = self.mesh_slots.generation(index);
        self.mesh_slots
            .live(index, generation)
            .then(|| MeshHandle::from_parts(index, generation))
    }

    /// How many times the mesh at `index` was replaced (or removed).
    /// Bumped by every [`Self::set_mesh`] of the mesh at `index`.
    pub fn mesh_revision(&self, index: usize) -> u64 {
        self.mesh_revisions.get(index).copied().unwrap_or(0)
    }

    /// How many times the texture at `index` was replaced (or removed).
    pub fn texture_revision(&self, index: usize) -> u64 {
        self.texture_revisions.get(index).copied().unwrap_or(0)
    }

    /// Whether the GPU draws `handle`'s texels (a render target or a
    /// stream, every frame) rather than only replacing them changes them;
    /// a foreign handle too.
    pub fn texture_drawn_on_gpu(&self, handle: TextureHandle) -> bool {
        self.textures
            .get(handle.index())
            .is_none_or(|t| t.drawn_on_gpu())
    }

    /// How many times the terrain at `index` was replaced or edited.
    pub fn terrain_revision(&self, index: usize) -> u64 {
        self.terrain_revisions.get(index).copied().unwrap_or(0)
    }

    pub fn mesh(&self, handle: MeshHandle) -> Option<&MeshData> {
        if !self.contains_mesh(handle) {
            return None;
        }
        self.meshes.get(handle.index())
    }

    /// An RGBA8 texture (`None` for a [`TextureUpload`] or a foreign handle).
    pub fn texture(&self, handle: TextureHandle) -> Option<&TextureData> {
        match self.textures.get(handle.index())?.cpu_source()? {
            TextureSource::Rgba(t) => Some(t),
            TextureSource::Encoded(_) | TextureSource::Target(_) => None,
        }
    }

    /// How a texture's texels are sampled: decoded from sRGB or as stored
    /// (a render target's are linear); `None` for a foreign handle.
    pub fn texture_color_space(&self, handle: TextureHandle) -> Option<ColorSpace> {
        Some(self.textures.get(handle.index())?.color_space)
    }

    /// Linear mean RGB of a texture (populated from cooked metadata for
    /// compressed textures or sampled from RGBA texels; survives CPU release).
    pub fn texture_mean(&self, handle: TextureHandle) -> Option<Vec3> {
        self.textures.get(handle.index())?.mean_rgb
    }

    /// The share of a texture an alpha test at half keeps; `None` where its
    /// texels were never held (an encoded one, a render target).
    pub(crate) fn texture_kept(&self, handle: TextureHandle) -> Option<f32> {
        self.textures.get(handle.index())?.kept
    }

    /// Whether every texel of a texture has full alpha, asked without loading
    /// released texels back. False where it is not known.
    pub fn texture_opaque(&self, handle: TextureHandle) -> bool {
        self.textures.get(handle.index()).is_some_and(|t| t.opaque)
    }

    /// A pre-encoded texture (`None` for an RGBA8 one or a foreign handle).
    pub fn texture_upload(&self, handle: TextureHandle) -> Option<&TextureUpload> {
        match self.textures.get(handle.index())?.cpu_source()? {
            TextureSource::Encoded(t) => Some(t),
            TextureSource::Rgba(_) | TextureSource::Target(_) => None,
        }
    }

    /// Width and height of any texture (a streamed one's whole chain's,
    /// [`RenderScene::set_texture_size`], whatever it holds now).
    pub fn texture_size(&self, handle: TextureHandle) -> Option<(u32, u32)> {
        let size = self.textures.get(handle.index())?.size;
        Some(self.texture_sizes.get(&handle).copied().unwrap_or(size))
    }

    /// The size [`RenderScene::texture_size`] reports for `handle` whatever
    /// levels it holds (`None`: its own): a texture streamed by its mips
    /// reports its whole chain's while it holds its tail, so a
    /// sprite, an image or a layout sized from it does not change when
    /// the levels above arrive. False for a bad handle.
    pub fn set_texture_size(&mut self, handle: TextureHandle, size: Option<(u32, u32)>) -> bool {
        if !self.texture_slots.live(handle.index(), handle.generation()) {
            return false;
        }
        match size {
            Some(s) => self.texture_sizes.insert(handle, s),
            None => self.texture_sizes.remove(&handle),
        };
        true
    }

    /// Every texture `material` samples: its maps and its physical
    /// extensions' (texture arrays aside). Empty for a bad handle.
    pub fn material_textures(&self, material: MaterialHandle) -> Vec<TextureHandle> {
        self.standard_material(material)
            .map(|m| {
                m.textures()
                    .into_iter()
                    .chain(m.physical_textures())
                    .chain(m.relief_textures())
                    .flatten()
                    .collect()
            })
            .unwrap_or_default()
    }

    /// Any material, in the form it is drawn.
    pub fn standard_material(&self, handle: MaterialHandle) -> Option<&StandardMaterial> {
        self.materials.get(handle.index())
    }

    /// Adds a material shader (`hooks.rs`). The cook validates shader
    /// assets; one added here directly is compiled when first drawn.
    pub fn add_shader(&mut self, shader: crate::MaterialShader) -> ShaderHandle {
        self.shaders.push(shader);
        ShaderHandle(self.shaders.len() as u32 - 1)
    }

    pub fn shaders(&self) -> &[crate::MaterialShader] {
        &self.shaders
    }

    /// Draws `material` with `shader` (`None`: the built-in hooks again),
    /// its parameters at the shader's defaults. False for a bad handle.
    pub fn set_material_shader(
        &mut self,
        material: MaterialHandle,
        shader: Option<ShaderHandle>,
    ) -> bool {
        let i = material.index();
        if !self.material_slots.live(i, material.generation())
            || shader.is_some_and(|s| s.index() >= self.shaders.len())
        {
            return false;
        }
        if self.material_shaders.len() <= i {
            self.material_shaders.resize(i + 1, None);
        }
        self.material_shaders[i] = shader.map(|s| (s, self.shaders[s.index()].defaults()));
        self.material_revisions[i] += 1;
        self.material_serial += 1;
        self.drawable_serial += 1;
        self.restamp_aliases(i);
        true
    }

    /// Sets parameter `name` of `material`'s shader (as many numbers as its
    /// type takes; missing ones are 0). False when the material has no
    /// shader or the shader no such parameter. Leaves the material's
    /// revision: the renderer writes changed parameters into the material's
    /// uniform in place (a new buffer and bind group per change cost the
    /// browser's GPU process about 1 ms each). A change parts the material
    /// from the copies it batches with ([`RenderScene::alias_material`])
    /// until they hold the same parameters again.
    pub fn set_shader_param(
        &mut self,
        material: MaterialHandle,
        name: &str,
        value: &[f32],
    ) -> bool {
        let i = material.index();
        let Some(Some((shader, params))) = self.material_shaders.get_mut(i) else {
            return false;
        };
        let Some((slot, kind)) = self.shaders[shader.index()].param(name) else {
            return false;
        };
        let mut v = [0.0; 4];
        for (d, s) in v.iter_mut().zip(value.iter().take(kind.count())) {
            *d = *s;
        }
        if params[slot] == v {
            return true;
        }
        params[slot] = v;
        self.material_serial += 1;
        self.restamp_aliases(i);
        true
    }

    /// `material`'s shader and parameters as a mesh draws it: none for a
    /// shader of [`crate::ShaderMode::Sprite`], which only sprites run.
    pub fn material_shader(
        &self,
        material: MaterialHandle,
    ) -> Option<(ShaderHandle, [[f32; 4]; crate::MAX_SHADER_PARAMS])> {
        self.material_shaders
            .get(material.index())
            .copied()
            .flatten()
            .filter(|(s, _)| self.shaders[s.index()].mode != crate::ShaderMode::Sprite)
    }

    /// `material`'s shader and parameters as a sprite draws it
    /// ([`crate::SpriteShading`]): a shader of hooks or of
    /// [`crate::ShaderMode::Sprite`], none for a full shader.
    pub fn sprite_shader(
        &self,
        material: MaterialHandle,
    ) -> Option<(ShaderHandle, [[f32; 4]; crate::MAX_SHADER_PARAMS])> {
        self.material_shaders
            .get(material.index())
            .copied()
            .flatten()
            .filter(|_| {
                self.material_slots
                    .live(material.index(), material.generation())
            })
            .filter(|(s, _)| {
                matches!(
                    self.shaders[s.index()].mode,
                    crate::ShaderMode::Hooks | crate::ShaderMode::Sprite
                )
            })
    }

    pub fn mesh_count(&self) -> usize {
        self.meshes.len()
    }

    pub fn texture_count(&self) -> usize {
        self.textures.len()
    }

    /// Every material's handle, in insertion order (tools that edit all of them).
    /// Every live material's handle, in slot order.
    pub fn material_handles(&self) -> impl Iterator<Item = MaterialHandle> + use<> {
        let live: Vec<MaterialHandle> = (0..self.materials.len())
            .filter_map(|i| {
                let generation = self.material_slots.generation(i);
                self.material_slots
                    .live(i, generation)
                    .then(|| MaterialHandle::from_parts(i, generation))
            })
            .collect();
        live.into_iter()
    }

    pub fn material_count(&self) -> usize {
        self.materials.len()
    }

    /// Stable identity of this scene store (used by `Renderer` to recognize
    /// retained GPU state across frames without re-uploading unchanged assets).
    pub fn id(&self) -> u64 {
        self.id
    }

    pub(crate) fn meshes(&self) -> &[MeshData] {
        &self.meshes
    }

    /// [`RenderScene::material_serial`]'s count of material changes.
    pub(crate) fn material_serial(&self) -> u64 {
        self.material_serial
    }

    pub(crate) fn materials(&self) -> impl Iterator<Item = (&StandardMaterial, u64)> {
        self.materials
            .iter()
            .zip(self.material_revisions.iter().copied())
    }
}
