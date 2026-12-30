//! Material bind groups.

use super::*;

/// Output of [`Renderer::material_bind_group`].
pub(crate) struct MaterialBindOutput {
    pub bind_group: wgpu::BindGroup,
    pub array: Option<wgpu::BindGroup>,
    pub factors: wgpu::Buffer,
    pub stochastic: wgpu::Buffer,
    pub bindless_fits: bool,
    pub bindless_record: crate::bindless::BindlessMaterialGpu,
}

impl Renderer {
    /// A material's standard group, its array-map group when it draws with
    /// array maps (made by the caller's [`material::ArrayMaps`]), and its
    /// uniform buffer and the stochastic lookup shared with the physical pass.
    /// `relief`: its [`Self::relief_pack`], in the dissolve map's place.
    pub(crate) fn material_bind_group(
        &self,
        index: usize,
        m: &StandardMaterial,
        custom: Option<[[f32; 4]; MAX_SHADER_PARAMS]>,
        previous: Option<[[f32; 4]; MAX_SHADER_PARAMS]>,
        relief: Option<&wgpu::TextureView>,
        // One of its textures is drawn anew each frame (a video, a view).
        live: bool,
    ) -> Result<MaterialBindOutput, RenderError> {
        let [
            map,
            metalness,
            roughness,
            normal,
            emissive,
            ao,
            gradient,
            dissolve,
        ] = m.textures();
        let texture = |t: Option<TextureHandle>| -> Result<Option<&GpuTexture>, RenderError> {
            match t {
                None => Ok(None),
                Some(h) => self
                    .rw
                    .cache
                    .textures
                    .get(h.index())
                    .map(Some)
                    .ok_or_else(|| {
                        RenderError::InvalidHandle(format!(
                            "material {index} uses texture {} (slot {})",
                            h.index(),
                            h.slot()
                        ))
                    }),
            }
        };
        let view = |t: Option<TextureHandle>, fallback: &wgpu::TextureView| {
            texture(t).map(|g| g.map_or_else(|| fallback.clone(), |g| g.view.clone()))
        };
        let base = view(map, &self.shared.default_white)?;
        let metal = view(metalness, &self.shared.default_white)?;
        let rough = view(roughness, &self.shared.default_white)?;
        let normal_gpu = texture(normal)?;
        let normal_view =
            normal_gpu.map_or_else(|| self.shared.default_normal.clone(), |g| g.view.clone());
        let emissive_view = view(emissive, &self.shared.default_white)?;
        let ao_view = view(ao, &self.shared.default_white)?;
        let gradient_view = view(gradient, &self.shared.default_white)?;
        let dissolve_view = match relief {
            Some(pack) => pack.clone(),
            None => view(dissolve, &self.shared.default_white)?,
        };
        let normal_encoding = normal_gpu.map_or(material::NormalEncoding::Xyz, |g| {
            material::NormalEncoding::of(g.format, g.normal_ra)
        });
        let mut uniform: MaterialUniform = material::uniform(m, normal_encoding);
        uniform.outline[0] = crate::post::line_colors::material_row(index) as f32;
        if relief.is_some() {
            [uniform.uv[9][2], uniform.uv[9][3]] = m.relief();
        }
        let stochastic = self
            .rw
            .cache
            .stochastic
            .get_or_init(|| crate::shading::stochastic::Prepare::new(&self.device))
            .lookup(
                &self.device,
                &self.queue,
                (m.stochastic > 0.0 && !m.draws_array_maps()).then_some([
                    &base,
                    &metal,
                    &rough,
                    &normal_view,
                    &emissive_view,
                    &ao_view,
                ]),
            );
        if live {
            uniform.flags[3] += 8192.0;
        }
        // The frame its colour may have changed in (hooks.rs `colour_moves`).
        uniform.stamp[0] = self.temporal.frame_index as u32;
        if let Some(c) = custom {
            uniform.custom = c;
            // The parameters the frames before drew, read in this frame
            // only (engine s100): a colour or texture edit keeps the
            // vertex's motion.
            uniform.previous_custom = previous.unwrap_or(c);
            uniform.stamp = [uniform.stamp[0], 0, 0, 0];
        }
        let tex_slot = |t: Option<TextureHandle>, default: u32| -> Option<u32> {
            match t {
                None => Some(default),
                Some(h) => {
                    let slot = 2u32.saturating_add(h.index() as u32);
                    (slot < crate::bindless::MAX_BINDLESS_TEXTURES).then_some(slot)
                }
            }
        };
        let slots = [
            tex_slot(map, 0),
            tex_slot(metalness, 0),
            tex_slot(roughness, 0),
            tex_slot(normal, 1),
            tex_slot(emissive, 0),
            tex_slot(ao, 0),
            tex_slot(gradient, 0),
            tex_slot(dissolve, 0),
        ];
        let bindless_fits = slots.iter().all(Option::is_some);
        let bindless_record = crate::bindless::BindlessMaterialGpu {
            factors: uniform,
            tex0: [
                slots[0].unwrap_or(0),
                slots[1].unwrap_or(0),
                slots[2].unwrap_or(0),
                slots[3].unwrap_or(1),
            ],
            tex1: [
                slots[4].unwrap_or(0),
                slots[5].unwrap_or(0),
                slots[6].unwrap_or(0),
                slots[7].unwrap_or(0),
            ],
        };
        // The array maps' views (a material shader keeps the standard path).
        let arrays = match self.lit.array_maps.as_ref() {
            Some(a) if custom.is_none() && m.draws_array_maps() => {
                let [map_array, normal_array] = m.array_maps().map(|h| {
                    h.map(|h| {
                        self.rw
                            .cache
                            .texture_arrays
                            .get(h.index())
                            .and_then(Option::as_ref)
                            .filter(|g| g.generation == h.generation())
                            .ok_or_else(|| {
                                RenderError::InvalidHandle(format!(
                                    "material {index} uses texture array {} (slot {})",
                                    h.index(),
                                    h.slot()
                                ))
                            })
                    })
                    .transpose()
                });
                let (map_array, normal_array) = (map_array?, normal_array?);
                let view = |g: Option<&texture_array::GpuTextureArray>,
                            fallback: &wgpu::TextureView| {
                    g.map_or_else(
                        || fallback.clone(),
                        |g| {
                            g.texture.create_view(&wgpu::TextureViewDescriptor {
                                dimension: Some(wgpu::TextureViewDimension::D2Array),
                                ..Default::default()
                            })
                        },
                    )
                };
                material::array_uniform(
                    &mut uniform,
                    m,
                    normal_array.map_or(material::NormalEncoding::Xyz, |g| {
                        material::NormalEncoding::of(g.info.format, g.info.normal_ra)
                    }),
                );
                Some((
                    a,
                    view(map_array, &a.white),
                    view(normal_array, &a.flat_normal),
                ))
            }
            _ => None,
        };
        let factors = crate::buffer_init(
            &self.device,
            &self.queue,
            &wgpu::util::BufferInitDescriptor {
                label: Some("material"),
                contents: bytemuck::bytes_of(&uniform),
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            },
        );
        let entries = [
            factors.as_entire_binding(),
            wgpu::BindingResource::TextureView(&base),
            wgpu::BindingResource::TextureView(&metal),
            wgpu::BindingResource::TextureView(&rough),
            wgpu::BindingResource::TextureView(&normal_view),
            wgpu::BindingResource::TextureView(&emissive_view),
            wgpu::BindingResource::TextureView(&ao_view),
            wgpu::BindingResource::Sampler(&self.shared.material_sampler),
            wgpu::BindingResource::TextureView(&gradient_view),
            wgpu::BindingResource::TextureView(&dissolve_view),
            stochastic.as_entire_binding(),
        ];
        let group = bind_group(
            &self.device,
            "material",
            &self.shared.material_layout,
            &entries,
        );
        let array = arrays.map(|(a, base, normal)| {
            let mut entries = entries.clone();
            entries[1] = wgpu::BindingResource::TextureView(&base);
            entries[4] = wgpu::BindingResource::TextureView(&normal);
            bind_group(&self.device, "material (array maps)", &a.layout, &entries)
        });
        Ok(MaterialBindOutput {
            bind_group: group,
            array,
            factors,
            stochastic,
            bindless_fits,
            bindless_record,
        })
    }

    /// A physical material's group for its lit pass (`physical.rs`): its
    /// standard uniform `factors`, the base colour, normal, emissive and
    /// gradient textures, its pack (made here unless a material with the
    /// same maps made it) and its physical uniform.
    pub(crate) fn physical_bind_group(
        &mut self,
        index: usize,
        m: &StandardMaterial,
        factors: &wgpu::Buffer,
        stochastic: &wgpu::Buffer,
        relief: Option<&wgpu::TextureView>,
        pack_batch: &mut crate::gpu::upload_budget::UploadBatch,
    ) -> Result<wgpu::BindGroup, RenderError> {
        if self.lit.physical.is_none() {
            self.lit.physical = Some(physical::PhysicalPipelines::new(
                &self.device,
                &self.shared.frame_layout,
                &self.shared.palette_layout,
                self.info.without.features().compose_lit(
                    physical_source(&hooks::default_hooks()),
                    self.info.tier == Tier::Full,
                ),
            ));
        }
        let mut plan = physical::pack_plan(m, |h| self.normal_encoding(h));
        // A compatibility mode texture is viewed as it was made, never as an array.
        let array_views =
            (self.device.features()).contains(wgpu::Features::CORE_FEATURES_AND_LIMITS);
        let direct = plan.direct.filter(|_| array_views);
        if direct.is_some() {
            plan = plan.bound_directly();
        }
        let array = wgpu::TextureViewDimension::D2Array;
        let made = if plan.layers.is_empty() {
            None
        } else {
            Some(self.packed(index, plan.key, &plan.layers, array, pack_batch)?)
        };
        let physical = self.lit.physical.as_ref().expect("made above");
        let gpu = |h: TextureHandle| {
            (self.rw.cache.textures.get(h.index())).ok_or_else(|| {
                RenderError::InvalidHandle(format!(
                    "material {index} uses texture {} (slot {})",
                    h.index(),
                    h.slot()
                ))
            })
        };
        let made = match direct {
            Some((source, _)) => {
                let texture = gpu(source)?.view.texture();
                Some(texture.create_view(&wgpu::TextureViewDescriptor {
                    label: Some("material pack"),
                    dimension: Some(array),
                    ..Default::default()
                }))
            }
            None => made,
        };
        let pack = made.as_ref().unwrap_or(&physical.empty_pack);
        let view =
            |t: u32, fallback: &wgpu::TextureView| -> Result<wgpu::TextureView, RenderError> {
                match TextureHandle::from_slot(t) {
                    None => Ok(fallback.clone()),
                    Some(h) => Ok(gpu(h)?.view.clone()),
                }
            };
        let base = view(m.map, &self.shared.default_white)?;
        let normal = view(m.normalMap, &self.shared.default_normal)?;
        let emissive = view(m.emissiveMap, &self.shared.default_white)?;
        let gradient = view(m.gradientMap, &self.shared.default_white)?;
        let uniform = crate::buffer_init(
            &self.device,
            &self.queue,
            &wgpu::util::BufferInitDescriptor {
                label: Some("physical material"),
                contents: bytemuck::bytes_of(&physical::uniform(
                    m,
                    plan.indices,
                    direct.map(|d| d.1),
                )),
                usage: wgpu::BufferUsages::UNIFORM,
            },
        );
        Ok(bind_group(
            &self.device,
            "physical material",
            &physical.material_layout,
            &[
                factors.as_entire_binding(),
                wgpu::BindingResource::TextureView(&base),
                wgpu::BindingResource::TextureView(&normal),
                wgpu::BindingResource::TextureView(&emissive),
                wgpu::BindingResource::Sampler(&self.shared.material_sampler),
                wgpu::BindingResource::TextureView(&gradient),
                wgpu::BindingResource::TextureView(pack),
                uniform.as_entire_binding(),
                stochastic.as_entire_binding(),
                wgpu::BindingResource::TextureView(relief.unwrap_or(&self.shared.default_white)),
            ],
        ))
    }

    /// The pack of a material's near detail ([`physical::relief_plan`]).
    pub(crate) fn relief_pack(
        &mut self,
        index: usize,
        m: &StandardMaterial,
        pack_batch: &mut crate::gpu::upload_budget::UploadBatch,
    ) -> Result<wgpu::TextureView, RenderError> {
        let (key, layer) = physical::relief_plan(m, |h| self.normal_encoding(h));
        let one = wgpu::TextureViewDimension::D2;
        self.packed(index, key, &[layer], one, pack_batch)
    }

    fn normal_encoding(&self, h: TextureHandle) -> material::NormalEncoding {
        (self.rw.cache.textures.get(h.index())).map_or(material::NormalEncoding::Xyz, |g| {
            material::NormalEncoding::of(g.format, g.normal_ra)
        })
    }

    /// `layers` packed, made here unless a material with the same maps made it.
    fn packed(
        &mut self,
        index: usize,
        key: physical::PackKey,
        layers: &[physical::PackLayer],
        dimension: wgpu::TextureViewDimension,
        pack_batch: &mut crate::gpu::upload_budget::UploadBatch,
    ) -> Result<wgpu::TextureView, RenderError> {
        if let Some(view) = self.rw.cache.packs.get(&key) {
            return Ok(view.clone());
        }
        let mut size = (1, 1);
        let mut sources = Vec::with_capacity(layers.len());
        for layer in layers {
            let mut views: [wgpu::TextureView; 4] =
                std::array::from_fn(|_| self.shared.default_white.clone());
            for (k, &h) in layer.sources.iter().enumerate() {
                let gpu = self.rw.cache.textures.get(h.index()).ok_or_else(|| {
                    RenderError::InvalidHandle(format!(
                        "material {index} uses texture {} (slot {})",
                        h.index(),
                        h.slot()
                    ))
                })?;
                let t = gpu.view.texture();
                size = (size.0.max(t.width()), size.1.max(t.height()));
                views[k] = gpu.view.clone();
            }
            sources.push((layer.uniform, views));
        }
        let packer = (self.lit.packer).get_or_insert_with(|| physical::Packer::new(&self.device));
        let encoder = pack_batch.reserve_passes(&self.device, &self.queue, sources.len() as u32);
        let sampler = &self.shared.material_sampler;
        let view = packer.pack(
            &self.device,
            &self.queue,
            encoder,
            &sources,
            size,
            sampler,
            dimension,
        );
        self.rw.cache.packs.insert(key, view.clone());
        Ok(view)
    }
}
