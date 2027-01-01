use super::*;

impl ScatterRenderer {
    pub(super) fn slots(
        device: &wgpu::Device,
        layout: &wgpu::BindGroupLayout,
        [wind_field, trample]: [&wgpu::TextureView; 2],
        n: u64,
    ) -> (wgpu::Buffer, wgpu::BindGroup) {
        let buffer = crate::traffic::create_buffer(
            device,
            &wgpu::BufferDescriptor {
                label: Some("scatter"),
                size: SLOT * n,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            },
        );
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("scatter"),
            layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                        buffer: &buffer,
                        offset: 0,
                        size: wgpu::BufferSize::new(std::mem::size_of::<ScatterGpu>() as u64),
                    }),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: wgpu::BindingResource::TextureView(wind_field),
                },
                wgpu::BindGroupEntry {
                    binding: 4,
                    resource: wgpu::BindingResource::TextureView(trample),
                },
            ],
        });
        (buffer, group)
    }

    /// The main camera's scatter group over the prepass's view depth
    /// `view` (renderer.rs `card_depth`), for [`Self::draw`]'s cards.
    pub(crate) fn card_depth_group(
        &self,
        device: &wgpu::Device,
        view: &wgpu::TextureView,
    ) -> Option<wgpu::BindGroup> {
        let (layout, _) = self.card_depth.as_ref()?;
        let mut cache = self.card_depth_cache.borrow_mut();
        Some(
            cache
                .get_or_insert_with((self.uniform.clone(), view.clone()), || {
                    device.create_bind_group(&wgpu::BindGroupDescriptor {
                        label: Some("scatter (prepass depth)"),
                        layout,
                        entries: &[
                            wgpu::BindGroupEntry {
                                binding: 0,
                                resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                                    buffer: &self.uniform,
                                    offset: 0,
                                    size: wgpu::BufferSize::new(
                                        std::mem::size_of::<ScatterGpu>() as u64
                                    ),
                                }),
                            },
                            wgpu::BindGroupEntry {
                                binding: 3,
                                resource: wgpu::BindingResource::TextureView(&self.wind_field),
                            },
                            wgpu::BindGroupEntry {
                                binding: 4,
                                resource: wgpu::BindingResource::TextureView(&self.trample),
                            },
                            wgpu::BindGroupEntry {
                                binding: 5,
                                resource: wgpu::BindingResource::TextureView(view),
                            },
                        ],
                    })
                })
                .clone(),
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn pipeline(
        &mut self,
        device: &wgpu::Device,
        shader: Option<usize>,
        side: Side,
        pass: ScatterPass,
        impostor: bool,
        stream: MeshStream,
        opaque_shadow: bool,
    ) {
        let opaque_shadow = opaque_shadow && !impostor && pass == ScatterPass::Shadow;
        let kind = pass as u8
            + if impostor { IMPOSTOR_KIND } else { 0 }
            + stream as u8
            + if opaque_shadow { OPAQUE_SHADOW_KIND } else { 0 };
        let key = if impostor {
            (None, Side::Double, kind)
        } else {
            (shader, side, kind)
        };
        if self.pipelines.contains_key(&key) || self.shadow_pipelines.contains_key(&key) {
            return;
        }
        if pass == ScatterPass::Shadow {
            let set = if impostor {
                self.card_shadows(device, false)
            } else {
                let module = shader
                    .map_or(&self.shadow_module, |sh| &self.hooked[&sh].2)
                    .clone();
                let (device, layout) = (device.clone(), self.shadow_layout.clone());
                Deferred::anywhere(move || {
                    Self::mesh_shadow_pipeline(
                        &device,
                        &layout,
                        &module,
                        side,
                        stream,
                        opaque_shadow,
                    )
                })
            };
            crate::deferred::Start::start(&set);
            self.shadow_pipelines.insert(key, set);
            return;
        }
        let (module, declared) = match shader {
            Some(sh) => (self.hooked[&sh].0.clone(), self.hooked[&sh].1),
            None => (self.lit_module.clone(), self.declared),
        };
        let (vs, fs, buffers, cull) = match (impostor, stream) {
            (true, _) => ("vs_impostor", "fs_impostor", IMPOSTOR_BUFFERS, None),
            (false, MeshStream::Plain) => ("vs", "fs", MESH_BUFFERS, crate::cull_mode(side)),
            (false, MeshStream::Foliage) => {
                ("vs_foliage", "fs", FOLIAGE_BUFFERS, crate::cull_mode(side))
            }
            (false, MeshStream::Rooted) => {
                ("vs_rooted", "fs", ROOTED_BUFFERS, crate::cull_mode(side))
            }
        };
        let d = LitDesc {
            label: match (impostor, pass) {
                (true, _) => "impostor",
                (false, ScatterPass::Prepass) => "scatter prepass",
                (false, _) => "scatter",
            },
            module,
            declared,
            vs,
            fs,
            buffers,
            cull,
            topology: if impostor {
                wgpu::PrimitiveTopology::TriangleStrip
            } else {
                wgpu::PrimitiveTopology::TriangleList
            },
        };
        // Over the prepass's own depth (single-sampled), the lit pass's
        // twin ([`EQUAL_KIND`]): a copy tests it for equality; a card, drawn
        // at its sphere's front, for LessEqual, and takes the surface the
        // prepass found (impostor.wgsl `fs_impostor_kept`).
        let twin = match (pass, impostor, &self.card_depth) {
            (ScatterPass::Prepass, true, Some((_, layout))) if self.samples == 1 => Some((
                LitDesc {
                    fs: "fs_impostor_behind",
                    ..d.clone()
                },
                layout,
                wgpu::CompareFunction::Greater,
            )),
            _ if pass != ScatterPass::Lit || self.samples != 1 => None,
            (_, false, _) => Some((
                LitDesc {
                    fs: "fs_equal",
                    ..d.clone()
                },
                &self.lit_fx_layout,
                wgpu::CompareFunction::Equal,
            )),
            (_, true, Some((_, layout))) => Some((
                LitDesc {
                    vs: "vs_impostor_front",
                    fs: "fs_impostor_kept",
                    ..d.clone()
                },
                layout,
                wgpu::CompareFunction::GreaterEqual,
            )),
            (_, true, None) => None,
        };
        if let Some((d, layout, over)) = twin {
            let equal = self.lit_variants(device, d, pass, layout.clone(), Some(over));
            self.pipelines
                .insert((key.0, key.1, key.2 + EQUAL_KIND), equal);
        }
        let p = self.lit_variants(device, d, pass, self.lit_fx_layout.clone(), None);
        self.pipelines.insert(key, p);
    }

    /// The lit or prepass `pass`'s pipeline of `d`, as the variant for the
    /// frame's features and the full one (pipeline_features.rs): the
    /// prepass's fragment entry is `d.fs` with `_prepass` (`fs_prepass` for
    /// `fs`); with `over`, the lit pass over the prepass's depth, tested
    /// by it ([`EQUAL_KIND`]).
    pub(super) fn lit_variants(
        &self,
        device: &wgpu::Device,
        d: LitDesc,
        pass: ScatterPass,
        layout: wgpu::PipelineLayout,
        over: Option<wgpu::CompareFunction>,
    ) -> LitVariants {
        let (device, samples) = (device.clone(), self.samples);
        let declared = match pass {
            ScatterPass::Prepass => d.declared.prepass(),
            _ => d.declared.lit(),
        };
        Variants::new(declared, move |features: Features| {
            let (layout, d) = (layout.clone(), d.clone());
            let constants = features.constants(declared);
            Deferred::from_render_desc_lazy(&device, move || {
                lit_pipeline_desc(&layout, &d, (pass, over), samples, &constants)
            })
        })
    }

    /// A scattered mesh's shadow pipeline (shadow_atlas.rs).
    fn mesh_shadow_pipeline(
        device: &wgpu::Device,
        layout: &wgpu::PipelineLayout,
        module: &wgpu::ShaderModule,
        side: Side,
        stream: MeshStream,
        opaque: bool,
    ) -> wgpu::RenderPipeline {
        let (buffers, vs) = match stream {
            MeshStream::Foliage => (FOLIAGE_BUFFERS, "vs_shadow_foliage"),
            // The bandwidth-bound cascades are cheaper hashing the pivots
            // themselves than fetching the camera's fourth stream.
            MeshStream::Rooted => (&ROOTED_BUFFERS[..3], "vs_shadow_rooted"),
            MeshStream::Plain => (MESH_BUFFERS, "vs_shadow"),
        };
        let fs = if opaque {
            "fs_shadow_opaque"
        } else {
            "fs_shadow"
        };
        crate::traffic::create_render_pipeline(
            device,
            &wgpu::RenderPipelineDescriptor {
                label: Some(if opaque {
                    "scatter shadow (opaque)"
                } else {
                    "scatter shadow"
                }),
                layout: Some(layout),
                vertex: wgpu::VertexState {
                    module,
                    entry_point: Some(vs),
                    compilation_options: Default::default(),
                    buffers,
                },
                primitive: wgpu::PrimitiveState {
                    cull_mode: crate::caster_cull(side),
                    unclipped_depth: device
                        .features()
                        .contains(wgpu::Features::DEPTH_CLIP_CONTROL),
                    ..Default::default()
                },
                depth_stencil: Some(crate::caster_depth()),
                multisample: Default::default(),
                fragment: crate::caster_fragment(module, Some(fs)),
                multiview_mask: None,
                cache: crate::pipeline_cache::of(device).as_ref(),
            },
        )
    }

    /// An impostor's (`impostor_shadow.wgsl`) or a crowd card's
    /// (`crowd_card_shadow.wgsl`) shadow pipeline: the card has no vertex
    /// buffer but the instances' (slot 0), both faces cast (shadow_atlas.rs).
    pub(super) fn card_shadows(
        &self,
        device: &wgpu::Device,
        card: bool,
    ) -> Deferred<wgpu::RenderPipeline> {
        let (label, entry, buffers) = match card {
            true => ("crowd card", "crowd_card", CARD_BUFFERS),
            false => ("impostor", "impostor", IMPOSTOR_BUFFERS),
        };
        let (device, layout, module) = (
            device.clone(),
            self.shadow_layout.clone(),
            self.shadow_module.clone(),
        );
        Deferred::anywhere(move || card_shadow(&device, (&layout, &module), label, entry, buffers))
    }
}

fn card_shadow(
    device: &wgpu::Device,
    (layout, module): (&wgpu::PipelineLayout, &wgpu::ShaderModule),
    label: &'static str,
    entry: &str,
    buffers: &[Option<wgpu::VertexBufferLayout<'static>>],
) -> wgpu::RenderPipeline {
    let (vs, fs) = (format!("vs_{entry}_shadow"), format!("fs_{entry}_shadow"));
    crate::traffic::create_render_pipeline(
        device,
        &wgpu::RenderPipelineDescriptor {
            label: Some(label),
            layout: Some(layout),
            vertex: wgpu::VertexState {
                module,
                entry_point: Some(&vs),
                compilation_options: Default::default(),
                buffers,
            },
            primitive: wgpu::PrimitiveState {
                topology: if entry == "impostor" {
                    wgpu::PrimitiveTopology::TriangleStrip
                } else {
                    wgpu::PrimitiveTopology::TriangleList
                },
                unclipped_depth: device
                    .features()
                    .contains(wgpu::Features::DEPTH_CLIP_CONTROL),
                ..Default::default()
            },
            depth_stencil: Some(crate::caster_depth()),
            multisample: Default::default(),
            fragment: crate::caster_fragment(module, Some(&fs)),
            multiview_mask: None,
            cache: crate::pipeline_cache::of(device).as_ref(),
        },
    )
}

/// The scattered meshes', impostors' and crowd cards' vertex buffers.
const MESH_BUFFERS: &[Option<wgpu::VertexBufferLayout<'static>>] = &[
    Some(crate::SCATTER_VERTEX_LAYOUT),
    Some(crate::INSTANCE_LAYOUT),
];
/// A foliage mesh's: its foliage stream third ([`FOLIAGE_KIND`]).
const FOLIAGE_BUFFERS: &[Option<wgpu::VertexBufferLayout<'static>>] = &[
    Some(crate::SCATTER_VERTEX_LAYOUT),
    Some(crate::INSTANCE_LAYOUT),
    Some(crate::FOLIAGE_LAYOUT),
];
const ROOTED_BUFFERS: &[Option<wgpu::VertexBufferLayout<'static>>] = &[
    Some(crate::SCATTER_VERTEX_LAYOUT),
    Some(wgpu::VertexBufferLayout {
        array_stride: 2 * crate::INSTANCE_STRIDE,
        step_mode: wgpu::VertexStepMode::Instance,
        attributes: &wgpu::vertex_attr_array![4 => Float32x3, 5 => Float32x3, 6 => Float32x3, 7 => Float32x3, 8 => Uint32x4,
            11 => Float32x4, 12 => Float32x4, 13 => Float32x4, 14 => Float32x4],
    }),
    Some(crate::FOLIAGE_LAYOUT),
    Some(wgpu::VertexBufferLayout {
        array_stride: 8,
        step_mode: wgpu::VertexStepMode::Vertex,
        attributes: &wgpu::vertex_attr_array![15 => Float32x2],
    }),
];
const IMPOSTOR_BUFFERS: &[Option<wgpu::VertexBufferLayout<'static>>] =
    &[Some(crate::INSTANCE_LAYOUT)];
pub(super) const CARD_BUFFERS: &[Option<wgpu::VertexBufferLayout<'static>>] = &[Some(CARD_LAYOUT)];

/// A lit or prepass pipeline of the scatter's lit module (or a material
/// shader's): its entries, vertex buffers and culled face.
#[derive(Clone)]
pub(super) struct LitDesc {
    pub label: &'static str,
    pub module: wgpu::ShaderModule,
    /// The features the module declares (pipeline_features.rs).
    pub declared: Features,
    pub vs: &'static str,
    pub fs: &'static str,
    pub buffers: &'static [Option<wgpu::VertexBufferLayout<'static>>],
    pub cull: Option<wgpu::Face>,
    pub topology: wgpu::PrimitiveTopology,
}

/// `d`'s `pass` pipeline with `constants` (the lit pass's into the HDR
/// target at `samples`, the prepass's into the G-buffer); `over`: the lit
/// pass's over the prepass's depth, which it tests with that function and
/// leaves as it is ([`EQUAL_KIND`]).
fn lit_pipeline_desc(
    layout: &wgpu::PipelineLayout,
    d: &LitDesc,
    (pass, over): (ScatterPass, Option<wgpu::CompareFunction>),
    samples: u32,
    constants: &[(&str, f64)],
) -> crate::deferred::OwnedRenderPipelineDesc {
    if pass == ScatterPass::Lit {
        let mut desc = crate::hdr_pipeline_desc(
            constants,
            wgpu::FrontFace::Ccw,
            crate::HdrPipeline {
                // opaque copies write alpha 1 (every sample); alpha-to-coverage materials their coverage;
                // over the prepass's depth, alpha 1 where the prepass kept the copy
                alpha_to_coverage: over.is_none(),
                label: d.label,
                layout,
                module: &d.module,
                vs: d.vs,
                fs: d.fs,
                buffers: d.buffers,
                cull: d.cull,
                depth_write: over.is_none(),
                depth_compare: over.unwrap_or(crate::LIT_DEPTH_COMPARE),
                blend: None,
                samples,
            },
        );
        desc.primitive.topology = d.topology;
        desc.label = format!("{} {}/{}", d.label, d.vs, d.fs).into();
        return desc;
    }
    let target = |format| {
        Some(wgpu::ColorTargetState {
            format,
            blend: None,
            write_mask: wgpu::ColorWrites::ALL,
        })
    };
    let fs = format!("{}_prepass", d.fs);
    let overrides: Vec<_> = constants
        .iter()
        .map(|&(k, v)| (k.to_owned().into(), v))
        .collect();
    let mut vertex_overrides = overrides.clone();
    if d.fs == "fs" {
        vertex_overrides.push(("SCATTER_PREPASS".into(), 1.0));
    }
    crate::deferred::OwnedRenderPipelineDesc {
        label: format!("{} {}/{}", d.label, d.vs, fs).into(),
        layout: Some(layout.clone()),
        vertex_module: d.module.clone(),
        vertex_entry: d.vs.into(),
        vertex_buffers: d
            .buffers
            .iter()
            .cloned()
            .map(|b| b.map(Into::into))
            .collect(),
        vertex_overrides,
        primitive: wgpu::PrimitiveState {
            topology: d.topology,
            cull_mode: d.cull,
            ..Default::default()
        },
        depth_stencil: Some(wgpu::DepthStencilState {
            format: crate::DEPTH_FORMAT,
            depth_write_enabled: Some(true),
            depth_compare: Some(wgpu::CompareFunction::Greater),
            stencil: Default::default(),
            bias: Default::default(),
        }),
        multisample: Default::default(),
        fragment: Some(crate::deferred::OwnedFragmentState {
            module: d.module.clone(),
            entry_point: fs.into(),
            overrides,
            targets: vec![
                target(crate::post::GBUFFER_FORMAT),
                target(crate::post::LINDEPTH_FORMAT),
                target(crate::post::OUTLINE_FORMAT),
                target(crate::post::MOTION_DEPTH_FORMAT),
            ],
        }),
        multiview_mask: None,
    }
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use super::*;
    use crate::ShadowFilter;
    use crate::pipeline_features::Features;

    async fn try_lit(
        device: &wgpu::Device,
        layout: &wgpu::PipelineLayout,
        desc: &LitDesc,
        over: Option<wgpu::CompareFunction>,
        samples: u32,
        constants: &[(&str, f64)],
    ) -> Result<(), String> {
        let v_scope = device.push_error_scope(wgpu::ErrorFilter::Validation);
        let i_scope = device.push_error_scope(wgpu::ErrorFilter::Internal);
        let _p = lit_pipeline_desc(layout, desc, (ScatterPass::Lit, over), samples, constants)
            .compile_sync(device);
        let i_err = i_scope.pop().await;
        let v_err = v_scope.pop().await;
        match i_err.or(v_err) {
            Some(err) => Err(err.to_string()),
            None => Ok(()),
        }
    }

    #[test]
    #[ignore = "requires GPU; skipped under OG_RENDERER=none"]
    fn scatter_lit_pipelines_compile() {
        pollster::block_on(async {
            let mut renderer = crate::Renderer::new(&crate::RenderDesc::default())
                .await
                .expect("GPU renderer");
            let device = renderer.device.clone();
            let kept_depth = renderer.info.caps.contains(crate::Caps::RG32_STORAGE);
            let off = renderer.info.without.features();
            let (scatter, _) = renderer.world.scatter.make();
            let layout = scatter.lit_fx_layout.clone();
            let pcss_module = scatter.lit_module.clone();
            let pcss_declared = scatter.declared;

            let make_module = |label, kept, pcss| {
                let src = off.compose_lit(
                    scatter_lit_source(&crate::hooks::default_hooks(), kept),
                    pcss,
                );
                let declared = Features::declared(&src);
                let module = crate::gpu::shader_module(
                    &device,
                    wgpu::ShaderModuleDescriptor {
                        label: Some(label),
                        source: wgpu::ShaderSource::Wgsl(src.into()),
                    },
                );
                (module, declared)
            };
            let (no_pcss_module, no_pcss_declared) =
                make_module("scatter (no pcss)", kept_depth, false);
            let (no_kept_module, no_kept_declared) = make_module("scatter (no kept)", false, true);

            let mut failures = Vec::new();
            let mut check = |label: String,
                             module: &wgpu::ShaderModule,
                             declared: Features,
                             samples: u32,
                             vs: &'static str,
                             buffers: &'static [Option<wgpu::VertexBufferLayout<'static>>],
                             fs: &'static str,
                             over: Option<wgpu::CompareFunction>,
                             f: Features| {
                let constants = f.constants(declared);
                let desc = LitDesc {
                    label: "scatter",
                    module: module.clone(),
                    declared,
                    vs,
                    fs,
                    buffers,
                    cull: crate::cull_mode(Side::Front),
                    topology: wgpu::PrimitiveTopology::TriangleList,
                };
                if let Err(err) =
                    pollster::block_on(try_lit(&device, &layout, &desc, over, samples, &constants))
                {
                    failures.push(format!("{label}: {err}"));
                }
            };

            let filters = [
                ("Hard", ShadowFilter::Hard),
                ("Soft", ShadowFilter::Soft),
                ("Layered", ShadowFilter::Layered),
            ];
            let frags = [
                ("fs", None),
                ("fs_equal", Some(wgpu::CompareFunction::Equal)),
            ];
            for (pcss, module, declared) in [
                (true, &pcss_module, pcss_declared),
                (false, &no_pcss_module, no_pcss_declared),
            ] {
                for &(fs, over) in &frags {
                    for &(filt_name, filt) in &filters {
                        check(
                            format!("pcss={pcss} s=1 {fs} LOCAL_LIGHTS {filt_name}"),
                            module,
                            declared,
                            1,
                            "vs",
                            MESH_BUFFERS,
                            fs,
                            over,
                            Features::LOCAL_LIGHTS.with_filter(filt),
                        );
                    }
                }
            }
            check(
                "pcss=true s=4 fs LOCAL_LIGHTS Hard".into(),
                &pcss_module,
                pcss_declared,
                4,
                "vs",
                MESH_BUFFERS,
                "fs",
                None,
                Features::LOCAL_LIGHTS.with_filter(ShadowFilter::Hard),
            );
            for (name, mask, filt) in [
                ("NONE", Features::NONE, ShadowFilter::Hard),
                ("GI", Features::GI, ShadowFilter::Hard),
                (
                    "LOCAL_LIGHTS|AREA",
                    Features::LOCAL_LIGHTS | Features::AREA,
                    ShadowFilter::Hard,
                ),
                (
                    "LOCAL_LIGHTS|DECALS",
                    Features::LOCAL_LIGHTS | Features::DECALS,
                    ShadowFilter::Hard,
                ),
                (
                    "LOCAL_LIGHTS|GI",
                    Features::LOCAL_LIGHTS | Features::GI,
                    ShadowFilter::Hard,
                ),
                (
                    "LOCAL_LIGHTS|WEATHER",
                    Features::LOCAL_LIGHTS | Features::WEATHER,
                    ShadowFilter::Hard,
                ),
                ("ALL", Features::ALL, ShadowFilter::Hard),
                ("ALL", Features::ALL, ShadowFilter::Soft),
                (
                    "ALL&!LOCAL_LIGHTS",
                    Features::ALL & !Features::LOCAL_LIGHTS,
                    ShadowFilter::Hard,
                ),
            ] {
                check(
                    format!("pcss=true s=1 fs {name} {filt:?}"),
                    &pcss_module,
                    pcss_declared,
                    1,
                    "vs",
                    MESH_BUFFERS,
                    "fs",
                    None,
                    mask.with_filter(filt),
                );
            }
            check(
                "pcss=true kept=false s=1 fs LOCAL_LIGHTS Hard".into(),
                &no_kept_module,
                no_kept_declared,
                1,
                "vs",
                MESH_BUFFERS,
                "fs",
                None,
                Features::LOCAL_LIGHTS.with_filter(ShadowFilter::Hard),
            );
            for (vs, buffers) in [
                ("vs_foliage", FOLIAGE_BUFFERS),
                ("vs_rooted", ROOTED_BUFFERS),
            ] {
                check(
                    format!("pcss=true s=1 {vs} fs LOCAL_LIGHTS Soft"),
                    &pcss_module,
                    pcss_declared,
                    1,
                    vs,
                    buffers,
                    "fs",
                    None,
                    Features::LOCAL_LIGHTS.with_filter(ShadowFilter::Soft),
                );
            }

            assert!(
                failures.is_empty(),
                "{} scatter pipeline compile failures:\n{}",
                failures.len(),
                failures.join("\n")
            );
        });
    }

    /// A solid cover's shadow asks its material's shader for no colour; one
    /// that is cut does, by the alpha test or a `discard` of the shader's own.
    #[test]
    #[ignore = "requires GPU; skipped under OG_RENDERER=none"]
    fn a_shaded_cover_casts_whole_unless_it_is_cut() {
        use crate::{InstanceSet, MaterialShader, ScatterDraw, ScatterInstances, shapes};
        use glam::{Mat4, Vec3};
        let cast = |alpha_test: f32, cut: &str| {
            let mut scene = crate::RenderScene::new();
            let ground = scene.add_mesh(shapes::cuboid(Vec3::new(20.0, 0.2, 20.0)));
            let white = scene.add_standard_material(Default::default());
            scene.add_instance(ground, white, Mat4::from_translation(Vec3::Y * -0.1));
            let mesh = scene.add_mesh(shapes::cuboid(Vec3::new(1.0, 3.0, 1.0)));
            let material = scene.add_standard_material(crate::StandardMaterial {
                alphaTest: alpha_test,
                ..Default::default()
            });
            let shader = scene.add_shader(MaterialShader {
                name: "post".into(),
                code: format!(
                    "fn surface_color(h: Hook, p: Params, c: vec4<f32>) -> vec4<f32> {{
                       if (h.local.y > 0.5) {{ {cut} }}
                       return c;
                     }}"
                ),
                params: Vec::new(),
                mode: Default::default(),
            });
            assert!(scene.set_material_shader(material, Some(shader)));
            let copy = og_render_data::instances::Instance::new(
                Vec3::Y * 1.5,
                glam::Quat::IDENTITY,
                Vec3::ONE,
                0,
                0,
            );
            let set = InstanceSet::new([0.0; 3], vec![copy]);
            scene.world.instance_sets.insert(0, set.into());
            scene.world.scatters.push(ScatterDraw {
                id: 1,
                terrain: 0,
                mesh,
                material,
                scatter: Default::default(),
                impostor: None,
                with: None,
                lods: Default::default(),
                lod_materials: Default::default(),
                instances: Some(ScatterInstances {
                    set: 0,
                    kind: 0,
                    transform: Mat4::IDENTITY,
                }),
            });
            scene.frame.camera.position = Vec3::new(2.0, 6.0, 8.0);
            scene.frame.camera.target = Vec3::ZERO;
            scene.lighting.light.direction_to_light = Vec3::new(1.0, 1.0, 0.5).normalize();
            scene.lighting.light.cast_shadows = true;
            let mut renderer = crate::Renderer::new_blocking(&crate::RenderDesc {
                width: 128,
                height: 128,
                antialias: crate::Antialias::Off,
                ..Default::default()
            })
            .expect("GPU renderer");
            renderer
                .render(&scene, &crate::RenderTarget::Offscreen)
                .expect("renders");
            let scatter = renderer.world.scatter.get().expect("a scatter");
            let kinds: Vec<u8> = scatter.shadow_pipelines.keys().map(|k| k.2).collect();
            let whole = kinds.iter().all(|k| k & OPAQUE_SHADOW_KIND != 0);
            (whole, renderer.read_offscreen().expect("reads back").pixels)
        };
        let (solid, tall) = cast(0.0, "return vec4<f32>(c.rgb, 0.0);");
        let (tested, by_alpha) = cast(0.5, "return vec4<f32>(c.rgb, 0.0);");
        let (discards, _) = cast(0.0, "discard;");
        assert_eq!((solid, tested, discards), (true, false, false));
        assert!(tall != by_alpha, "nothing is cut");
    }
}
