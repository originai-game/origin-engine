//! The sprites' resources for the frame: every run's texture, normal map,
//! hook and array groups (the camera's, the views' and the probe faces'),
//! the GPU tile chunks' pipelines and draws, the sprite meshes' corners, and
//! the particle systems' texture groups, in that order.

use super::*;

pub(super) struct PrepareSpriteGroupsInputs<'a> {
    pub scene: &'a RenderScene,
    pub sprite_frame: &'a sprites::SpriteFrame,
    pub view_sprites: &'a [Vec<sprites::SpriteRun>],
    pub view_glow_runs: &'a [Vec<sprites::SpriteRun>],
    pub face_sprites: &'a [Vec<sprites::SpriteRun>],
    pub view_boards: &'a [sprites::Billboards],
    pub face_boards: &'a [sprites::Billboards],
    pub gpu_sprites: &'a sprites::GpuSprites,
    pub light_slots: &'a crate::light2d::LightSlots,
    pub lit_range: Option<(i32, i32)>,
    pub particle_frame: &'a particles_gpu::ParticleFrame,
}

impl Renderer {
    /// Makes the groups and buffers the frame's sprite runs, tiles and sprite meshes draw with.
    #[allow(clippy::too_many_lines)]
    pub(super) fn prepare_sprite_groups(
        &mut self,
        PrepareSpriteGroupsInputs {
            scene,
            sprite_frame,
            view_sprites,
            view_glow_runs,
            face_sprites,
            view_boards,
            face_boards,
            gpu_sprites,
            light_slots,
            lit_range,
            particle_frame,
        }: PrepareSpriteGroupsInputs<'_>,
    ) {
        let lit = |layer: i32, mask: u32| light_slots.lit(lit_range, layer, mask);
        for run in sprite_frame
            .runs
            .iter()
            .chain(&sprite_frame.glow_runs)
            .chain(view_sprites.iter().flatten())
            .chain(view_glow_runs.iter().flatten())
            .chain(face_sprites.iter().flatten())
            .chain(sprite_frame.billboards.iter().map(|b| &b.1))
            .chain(&sprite_frame.billboard_shadows)
            .chain(
                view_boards
                    .iter()
                    .chain(face_boards)
                    .flat_map(|(b, s)| b.iter().map(|b| &b.1).chain(s)),
            )
        {
            // A 2D particle system simulated in compute: as its source.
            let source = match run.source {
                RunSource::Particles(k) => gpu_sprites.ranges[k as usize].source,
                RunSource::Tiles(k) => RunSource::Sprite(
                    SpriteBlend::Alpha,
                    Some(
                        scene.sprite.tile_layers
                            [gpu_sprites.tiles.as_ref().expect("GPU tiles")[k as usize].layer]
                            .texture,
                    ),
                ),
                source => source,
            };
            match source {
                RunSource::Sprite(_, t) => {
                    self.sprite_group(t);
                    if let Some(t) = t {
                        self.sprite_normal_group(scene, t);
                    }
                }
                RunSource::Shaded(_, t, m) => {
                    self.sprite_group(t);
                    self.sprite_hooks_prepare(scene, m);
                }
                RunSource::Array(_, a) => self.sprite_array_group(scene, a),
                RunSource::Mesh(i) => {
                    let t = scene.sprite.sprite_meshes[i as usize].texture;
                    self.sprite_group(t);
                    if let Some(t) = t {
                        self.sprite_normal_group(scene, t);
                    }
                }
                _ => {}
            }
        }
        if let Some(draws) = &gpu_sprites.tiles
            && (!draws.is_empty() || self.sprite.tiles_gpu.is_some())
        {
            let tiles = self.sprite.tiles_gpu.get_or_insert_with(|| {
                tiles_gpu::Tiles::new(
                    &self.device,
                    [
                        &self.shared.frame_layout,
                        &self.sprite.sprite_layout,
                        &self.sprite.sprite_fx_layout,
                    ],
                    self.samples,
                    self.info.without.features(),
                )
            });
            tiles.prepare(
                &self.device,
                &self.queue,
                scene,
                draws,
                self.sprite.sprite_normals.as_ref().map(|n| {
                    [
                        &self.shared.frame_layout,
                        &n.layout,
                        &self.sprite.sprite_fx_layout,
                    ]
                }),
                self.samples,
            );
        }
        // The sprite meshes' corners (sprite_mesh.rs), lit as their layers' sprites.
        if !scene.sprite.sprite_meshes.is_empty() {
            let corners = sprite_mesh::vertices(scene, lit, self.sprite.sprite_skin_supported);
            let meshes = self.sprite.sprite_meshes.get_or_insert_with(|| {
                sprite_mesh::SpriteMeshRenderer::new(
                    &self.device,
                    [
                        &self.shared.frame_layout,
                        &self.sprite.sprite_layout,
                        &self.sprite.sprite_fx_layout,
                    ],
                    self.samples,
                    self.sprite.sprite_skin_supported,
                    self.info.without.features(),
                )
            });
            if let Some(skin) = &mut meshes.skin {
                skin.prepare(
                    &self.device,
                    &self.queue,
                    scene,
                    self.sprite.sprite_normals.as_ref().map(|n| {
                        [
                            &self.shared.frame_layout,
                            &n.layout,
                            &self.sprite.sprite_fx_layout,
                        ]
                    }),
                    self.samples,
                );
            }
            grow_and_write(
                &self.device,
                &self.queue,
                &mut meshes.buffer,
                "sprite meshes",
                bytemuck::cast_slice(&corners),
            );
        }
        for s in &particle_frame.systems {
            self.sprite_group(s.texture);
        }
        // Under-scene and over-scene video / camera plates (plate.wgsl, drawn in pass_main.rs).
        let bg = match scene.lighting.background() {
            Background::Color(c) => [c.x, c.y, c.z, 1.0],
            _ => [0.0, 0.0, 0.0, 1.0],
        };
        let aspect = self.width as f32 / self.height.max(1) as f32;
        self.prepare_plate(scene.frame.plate, false, aspect, bg);
        self.prepare_plate(scene.frame.plate_over, true, aspect, bg);
    }

    fn prepare_plate(&mut self, plate: Option<FramePlate>, over: bool, aspect: f32, bg: [f32; 4]) {
        let Some(p) = plate.filter(FramePlate::active) else {
            return;
        };
        let valid = |t: Option<TextureHandle>| -> Option<usize> {
            t.map(TextureHandle::index)
                .filter(|&i| i < self.rw.cache.textures.len())
        };
        let cur_idx = valid(p.texture);
        let prev_idx = valid(p.previous);
        if cur_idx.is_none() && prev_idx.is_none() {
            return;
        }
        let rev = |idx: Option<usize>| -> u64 {
            idx.and_then(|i| self.rw.cache.texture_revisions.get(i).copied())
                .unwrap_or(0)
        };
        let nearest = cur_idx
            .or(prev_idx)
            .and_then(|i| self.rw.cache.filters.get(i).copied())
            .is_some_and(TextureFilter::is_nearest);
        let key: PlateCacheKey = (cur_idx, prev_idx, rev(cur_idx), rev(prev_idx), nearest);
        let u = PlateUniform {
            params: [
                p.mix.clamp(0.0, 1.0),
                f32::from(p.fit == PlateFit::Contain),
                f32::from(cur_idx.is_some()),
                f32::from(prev_idx.is_some()),
            ],
            flags: [f32::from(p.alpha), aspect, 0.0, 0.0],
            bg,
        };
        let uniform_buf = if over {
            &self.sprite.plate_over_uniform
        } else {
            &self.sprite.plate_under_uniform
        };
        crate::traffic::write_buffer(&self.queue, uniform_buf, 0, bytemuck::bytes_of(&u));
        let cached = if over {
            &mut self.sprite.plate_over_group
        } else {
            &mut self.sprite.plate_under_group
        };
        if cached.as_ref().is_some_and(|(k, _)| *k == key) {
            return;
        }
        let cur_view = cur_idx.map_or(&self.shared.default_white, |i| {
            &self.rw.cache.textures[i].view
        });
        let prev_view = prev_idx.map_or(&self.shared.default_white, |i| {
            &self.rw.cache.textures[i].view
        });
        let sampler = if nearest {
            &self.sprite.sprite_sampler_nearest
        } else {
            &self.sprite.sprite_sampler
        };
        let group = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some(if over { "plate over" } else { "plate under" }),
            layout: &self.sprite.plate_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(cur_view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(prev_view),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::Sampler(sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: uniform_buf.as_entire_binding(),
                },
            ],
        });
        *cached = Some((key, group));
    }
}
