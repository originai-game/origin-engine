//! The effect bind groups (`FxGroups`): the effects uniform, the AO and
//! planar reflection views, the decals' atlas and buffers, the sprites' light
//! map and directions; rebuilt only when what they read changed.

use super::*;

impl Renderer {
    /// Remakes the effect bind groups when their key changed. `ao`: the AO
    /// target is drawn (AO, GI or contact shadows); `reflection`: the frame
    /// draws a planar reflection.
    pub(super) fn update_fx_groups(&mut self, scene: &RenderScene, ao: bool, reflection: bool) {
        // The effect bind groups, rebuilt only when what they read changed.
        let fx_key = (
            self.graph.generation,
            scene.id(),
            self.lights.decal_atlas.as_ref().map(|a| a.generation),
            self.lights.decal_buffers.generation,
            ao,
            scene.sprite.lighting_2d.is_some(),
            reflection,
            self.world.cover_field.revision(),
        );
        if self.lights.fx_groups.as_ref().map(|g| g.key) != Some(fx_key) {
            // `Renderer::decal_atlas_view`, borrowing only the lights.
            let atlas_view = self
                .lights
                .decal_atlas
                .as_ref()
                .map_or(&self.shared.default_white, |a| &a.view);
            let ao_view = if ao {
                self.graph.view(GraphTarget::Ao)
            } else {
                &self.post.white_ao
            };
            self.world.terrain_fx.bind(
                &self.device,
                crate::terrain::fx::TerrainFxBinds {
                    fx: &self.lights.fx_buffer,
                    ao: ao_view,
                    white: &self.post.white_ao,
                    atlas: atlas_view,
                    sampler: &self.shared.trilinear_sampler,
                    records: &self.lights.decal_buffers,
                    trample: &self.world.trample.stored,
                    cover: self.world.cover_field.reader(),
                },
            );
            // This frame's planar reflection, for the material shaders that
            // read it (pbr.wgsl `planar_reflection`; fx `reserved` says
            // whether it is there).
            let planar_view = if reflection {
                self.graph.view(GraphTarget::Reflection(0))
            } else {
                &self.post.white
            };
            let lightmap_view = if scene.sprite.lighting_2d.is_some() {
                self.graph.view(GraphTarget::Lightmap)
            } else {
                &self.shared.default_white
            };
            // The lights' directions (normal-mapped receivers), black
            // (none) without.
            let lightdir_view = self
                .graph
                .try_view(GraphTarget::Lightdir)
                .unwrap_or(&self.post.black);
            let sprite_group = |light: &wgpu::TextureView, dir, label: &str| {
                bind_group(
                    &self.device,
                    label,
                    &self.sprite.sprite_fx_layout,
                    &[
                        wgpu::BindingResource::TextureView(light),
                        wgpu::BindingResource::Sampler(&self.shared.trilinear_sampler),
                        self.sprite.sprite_fx_buffer.as_entire_binding(),
                        wgpu::BindingResource::TextureView(dir),
                    ],
                )
            };
            let groups = FxGroups {
                key: fx_key,
                fx: fx::fx_group(
                    &self.device,
                    "fx",
                    &self.shared.fx_layout,
                    &[
                        self.lights.fx_buffer.as_entire_binding(),
                        wgpu::BindingResource::TextureView(ao_view),
                        wgpu::BindingResource::TextureView(atlas_view),
                        wgpu::BindingResource::Sampler(&self.shared.trilinear_sampler),
                        wgpu::BindingResource::TextureView(planar_view),
                    ][..if self.planar_slot() { 5 } else { 4 }],
                    &self.lights.decal_buffers,
                ),
                prepass_fx: fx::fx_group(
                    &self.device,
                    "prepass fx",
                    &self.shared.fx_layout,
                    &[
                        self.lights.fx_buffer.as_entire_binding(),
                        wgpu::BindingResource::TextureView(&self.post.white_ao),
                        wgpu::BindingResource::TextureView(atlas_view),
                        wgpu::BindingResource::Sampler(&self.shared.trilinear_sampler),
                        wgpu::BindingResource::TextureView(&self.post.white),
                    ][..if self.planar_slot() { 5 } else { 4 }],
                    &self.lights.decal_buffers,
                ),
                fx_lean: self.fx_lean_group(&self.lights.fx_buffer, ao_view, atlas_view),
                sprite: sprite_group(lightmap_view, lightdir_view, "sprite fx"),
                // The glow pass draws into a target that may alias the light
                // map: its sprites read a placeholder instead.
                glow: sprite_group(
                    &self.shared.default_white,
                    &self.post.black,
                    "sprite fx (glow)",
                ),
            };
            self.lights.fx_groups = Some(groups);
        }
    }
}
