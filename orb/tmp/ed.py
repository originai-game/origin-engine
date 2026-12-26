import re
B='crates/og-render/src/'
def ed(path,*pairs):
    s=open(path).read()
    for a,b,*n in pairs:
        k=n[0] if n else 1
        assert s.count(a)==k,(path,s.count(a),a)
        s=s.replace(a,b)
    open(path,'w').write(s)
S='crates/og-render-data/shaders/'
s=open(S+'water_gather.wgsl').read()
s=s.replace('OG_WATER_LIGHT','OG_WATER_GATHERED').replace('var water_light:','var water_gathered:')
s=s.replace('water_light_tile','gathered_tile').replace('water_light_at','gathered_at').replace('textureDimensions(water_light)','textureDimensions(water_gathered)')
s=s.replace('(2, water_light,','(2, water_gathered,').replace('(3, water_light,','(3, water_gathered,').replace('Level(water_light,','Level(water_gathered,')
open(S+'water_gather.wgsl','w').write(s)
print(re.findall(r'.*water_light.*',s))

ed(B+'graph/resources.rs',('    UnderDepth,\n','    UnderDepth,\n    /// The irradiance field gathered on the water\'s surface.\n    WaterLight,\n'),
 ('            Self::UnderDepth => "under-depth".into(),\n','            Self::UnderDepth => "under-depth".into(),\n            Self::WaterLight => "water-light".into(),\n'))
ed(B+'post/plan/pass.rs',('''    /// (`probe_light.rs`, compute) into layers two and three of `ao`.
    ProbeLight,
''','''    /// (`probe_light.rs`, compute) into layers two and three of `ao`.
    ProbeLight,
    /// The same for the water's surface, after its prepass, into a texture
    /// of its own (`water-light`).
    WaterLight,
'''),('            FramePass::ProbeLight => "probe-light".into(),\n','            FramePass::ProbeLight => "probe-light".into(),\n            FramePass::WaterLight => "water-light".into(),\n'))
ed(B+'post/plan.rs',('            | FramePass::ProbeLight\n','            | FramePass::ProbeLight\n            | FramePass::WaterLight\n'))
ed(B+'post/plan/ao.rs',('''        _ => unreachable!("{p:?} is not an AO pass"),''','''        FramePass::WaterLight => {
            g.pass(
                key,
                PassKind::Compute,
                &[GraphTarget::LinDepth, GraphTarget::UnderDepth],
                &[GraphTarget::WaterLight],
            );
        }
        _ => unreachable!("{p:?} is not an AO pass"),'''))
ed(B+'post/plan/scene.rs',('''                reads.push(GraphTarget::UnderDepth);
            }
''','''                reads.push(GraphTarget::UnderDepth);
            }
            if has(FramePass::WaterLight) {
                reads.push(GraphTarget::WaterLight);
            }
'''))
ed(B+'post/plan/targets.rs',('''            wgpu::TextureUsages::TEXTURE_BINDING | usage,
        ),
    );
}
''','''            wgpu::TextureUsages::TEXTURE_BINDING | usage,
        ),
    );
    if cx.has(FramePass::WaterLight) {
        g.transient(
            GraphTarget::WaterLight,
            desc(
                cfg.width,
                cfg.height,
                crate::ssgi::GI_FORMAT,
                1,
                wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::STORAGE_BINDING,
            ),
        );
    }
}
'''))
ed(B+'renderer/render/schedule.rs',('''        name: "probe-light",
        needs: Caps::COMPUTE.union(PREPASS),
    },
''','''        name: "probe-light",
        needs: Caps::COMPUTE.union(PREPASS),
    },
    PassDesc {
        pass: FramePass::WaterLight,
        name: "water-light",
        needs: Caps::COMPUTE
            .union(PREPASS)
            .union(WaterPrepassPass::DESC.needs),
    },
'''),('''    pub probe_light: bool,
''','''    pub probe_light: bool,
    /// The same on the water's surface, in a frame with its prepass.
    pub water_light: bool,
'''),('''        push(FramePass::WaterPrepass);
''','''        push(FramePass::WaterPrepass);
        if d.water_light {
            push(FramePass::WaterLight);
        }
'''))
ed(B+'renderer/render/pass_list.rs',('                probe_light: effects.probe_light,\n','                probe_light: effects.probe_light,\n                water_light: effects.water_light,\n'))
ed(B+'renderer/render/effects.rs',('''    pub probe_light: bool,
''','''    pub probe_light: bool,
    /// The water in the prepass reads it so too.
    pub water_light: bool,
'''),('''        let probe_light = post_fx.gi.is_some_and(|g| g.intensity > 0.0)
            && has_3d_geometry
            && scene.frame.quality.global_illumination
            && !self.info.without.contains(LitFeatures::GI)
            && (ao_target || contact)
''','''        let field = post_fx.gi.is_some_and(|g| g.intensity > 0.0)
            && scene.frame.quality.global_illumination
            && !self.info.without.contains(LitFeatures::GI);
        let water_light = field && !scene_water.is_empty() && self.runs(FramePass::WaterLight);
        let probe_light = field
            && has_3d_geometry
            && (ao_target || contact)
'''),('                probe_light: false,\n','                probe_light: false,\n                water_light: false,\n'),
('            probe_light,\n            bent,','            probe_light,\n            water_light,\n            bent,'))
ed(B+'post/graph.rs',('    probe_light: Option<probe_light::ProbeLightBind>,\n','    probe_light: Option<probe_light::ProbeLightBind>,\n    water_light: Option<probe_light::ProbeLightBind>,\n'),
('''                        depth: cx.depth(),
                        gbuffer: cx.gbuffer(),
                        field: cx.field,
                        sampler: &cx.passes.sampler,
                        out: [2, 3].map(|layer| cx.view(GraphTarget::AoLayer(layer))),
                    },
                )
            }),
''','''                        depth: cx.depth(),
                        surface: cx.gbuffer(),
                        field: cx.field,
                        sampler: &cx.passes.sampler,
                        out: &[2, 3].map(|layer| cx.view(GraphTarget::AoLayer(layer))),
                    },
                )
            }),
            water_light: cx.has(FramePass::WaterLight).then(|| {
                cx.passes.water_light.bind(
                    cx.device,
                    &probe_light::ProbeLightInputs {
                        fx: &cx.passes.fx_buffer,
                        depth: cx.depth(),
                        surface: cx.view(GraphTarget::UnderDepth),
                        field: cx.field,
                        sampler: &cx.passes.sampler,
                        out: &[cx.view(GraphTarget::WaterLight)],
                    },
                )
            }),
'''),('''        if pass == FramePass::GiDenoise {
''','''        if pass == FramePass::WaterLight {
            let bind = self.water_light.as_ref().expect("water light bound");
            return Some(cx.passes.water_light.encode(encoder, bind));
        }
        if pass == FramePass::GiDenoise {
'''))
ed(B+'post/mod.rs',('    pub probe_light: probe_light::ProbeLightPass,\n','    pub probe_light: probe_light::ProbeLightPass,\n    /// The same on the water\'s surface.\n    pub water_light: probe_light::ProbeLightPass,\n'))
ed(B+'post/passes.rs',('            probe_light: probe_light::ProbeLightPass::new(device),\n','            probe_light: probe_light::ProbeLightPass::new(device, probe_light::Surfaces::Opaque),\n            water_light: probe_light::ProbeLightPass::new(device, probe_light::Surfaces::Water),\n'))
ed(B+'renderer/render/draw_frame.rs',('            !quality.global_illumination || post.gi.is_none() || self.post.probe_light.ahead(),\n','''            !quality.global_illumination || post.gi.is_none() || self.post.probe_light.ahead(),
            !quality.global_illumination
                || post.gi.is_none()
                || scene.world.water.is_empty()
                || self.post.water_light.ahead(),
'''))
ed(B+'post/probe_light.rs',('''//! always gather.
//!
//! Cost: two gathers for every four pixels, however many fragments and
//! sides the lit passes shade there.
''','''//! always gather.
//!
//! The water's surface has a pass of its own after its prepass
//! (`water-light`, [`Surfaces::Water`]): the opaque surfaces keep theirs,
//! which the ground under the water is lit by.
//!
//! Cost: two gathers for every four pixels, however many fragments and
//! sides the lit passes shade there; the water's, one for every four pixels
//! it covers.
'''),('''pub(crate) struct ProbeLightPass {
    layout''','''/// The surfaces a pass gathers the field for.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Surfaces {
    /// The prepass's, by its normals (the gbuffer), both sides.
    Opaque,
    /// The water's over them, where the view depth is not the one under it.
    Water,
}

pub(crate) struct ProbeLightPass {
    surfaces: Surfaces,
    layout'''),('''/// What the pass reads: the prepass's view depth and gbuffer, the field's
/// buffer and moments and the sampler they are read with.
''','''/// What the pass reads: the prepass's view depth and what tells its
/// surfaces ([`Surfaces`]: the gbuffer, the view depth under the water), the
/// field's buffer and moments and the sampler they are read with; and the
/// layers it writes, two for the opaque surfaces, one for the water.
'''),('    pub gbuffer: &\'a wgpu::TextureView,\n','    pub surface: &\'a wgpu::TextureView,\n'),
("    pub out: [&'a wgpu::TextureView; 2],\n","    pub out: &'a [&'a wgpu::TextureView],\n"),
('''impl ProbeLightPass {
    pub fn new(device: &wgpu::Device) -> ProbeLightPass {
''','''impl Surfaces {
    fn label(self) -> &'static str {
        match self {
            Surfaces::Opaque => "probe-light",
            Surfaces::Water => "water-light",
        }
    }

    /// The binding of [`ProbeLightInputs::surface`].
    fn binding(self) -> u32 {
        match self {
            Surfaces::Opaque => 2,
            Surfaces::Water => 8,
        }
    }
}

impl ProbeLightPass {
    pub fn new(device: &wgpu::Device, surfaces: Surfaces) -> ProbeLightPass {
'''),('''        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("probe light"),
            entries: &[
                entry(0, fsr::binding_type(B::Uniform)),
                entry(1, fsr::binding_type(B::Tex(false))),
                entry(2, fsr::binding_type(B::Tex(false))),
                entry(3, fsr::binding_type(B::Ro)),
                entry(
                    4,
                    wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2Array,
                        multisampled: false,
                    },
                ),
                entry(5, fsr::binding_type(B::Sampler)),
                entry(6, out()),
                entry(7, out()),
            ],
        });
''','''        let mut entries = vec![
            entry(0, fsr::binding_type(B::Uniform)),
            entry(1, fsr::binding_type(B::Tex(false))),
            entry(surfaces.binding(), fsr::binding_type(B::Tex(false))),
            entry(3, fsr::binding_type(B::Ro)),
            entry(
                4,
                wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: true },
                    view_dimension: wgpu::TextureViewDimension::D2Array,
                    multisampled: false,
                },
            ),
            entry(5, fsr::binding_type(B::Sampler)),
            entry(6, out()),
        ];
        if surfaces == Surfaces::Opaque {
            entries.push(entry(7, out()));
        }
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some(surfaces.label()),
            entries: &entries,
        });
'''),('                label: Cow::Borrowed("probe light"),\n','                label: Cow::Borrowed(surfaces.label()),\n'),
('                    label: Some("probe light"),\n                    bind','                    label: Some(surfaces.label()),\n                    bind'),
('                entry_point: Cow::Borrowed("cs_probe_light"),\n','''                entry_point: Cow::Borrowed(match surfaces {
                    Surfaces::Opaque => "cs_probe_light",
                    Surfaces::Water => "cs_water_light",
                }),
'''),('        ProbeLightPass { layout, pipeline }\n','''        ProbeLightPass {
            surfaces,
            layout,
            pipeline,
        }
'''),('''        ProbeLightBind {
            group: crate::volumetric::bind_at(
                device,
                "probe light",
                &self.layout,
                &[
                    (0, i.fx.as_entire_binding()),
                    (1, tex(i.depth)),
                    (2, tex(i.gbuffer)),
                    (3, i.field.0.as_entire_binding()),
                    (4, tex(i.field.1)),
                    (5, wgpu::BindingResource::Sampler(i.sampler)),
                    (6, tex(i.out[0])),
                    (7, tex(i.out[1])),
                ],
            ),
''','''        let mut resources = vec![
            (0, i.fx.as_entire_binding()),
            (1, tex(i.depth)),
            (self.surfaces.binding(), tex(i.surface)),
            (3, i.field.0.as_entire_binding()),
            (4, tex(i.field.1)),
            (5, wgpu::BindingResource::Sampler(i.sampler)),
        ];
        resources.extend((6..).zip(i.out.iter().map(|o| tex(o))));
        ProbeLightBind {
            group: crate::volumetric::bind_at(
                device,
                self.surfaces.label(),
                &self.layout,
                &resources,
            ),
'''),('            label: Some("probe-light"),\n','            label: Some(self.surfaces.label()),\n'))
W=B+'systems/water/'
ed(W+'bind.rs',('''//! | 11 | `clip_grid`: the clipmap's displaced points (rgba32float array) | V |
''','''//! | 11 | `clip_grid`: the clipmap's displaced points (rgba32float array) | V |
//! | 12 | `water_gathered`: the irradiance field's light on the surface, gathered on the screen (filterable) | F |
'''),("    pub clip_grid: Option<&'a wgpu::TextureView>,\n","    pub clip_grid: Option<&'a wgpu::TextureView>,\n    pub gathered: Option<&'a wgpu::TextureView>,\n"),
('                entry(11, S::VERTEX, texture(false, true)),\n','                entry(11, S::VERTEX, texture(false, true)),\n                entry(12, S::FRAGMENT, texture(true, false)),\n'),
('            TextureView(views.clip_grid.unwrap_or(&self.grid)),\n','            TextureView(views.clip_grid.unwrap_or(&self.grid)),\n            TextureView(views.gathered.unwrap_or(&self.color)),\n'),
('''    /// A filterable rgba16float texel (no planar reflection, no
    /// disturbance) and''','''    /// A filterable rgba16float texel (no planar reflection, no
    /// disturbance, no light gathered on the screen) and'''))
ed(W+'bodies.rs',('''    Option<wgpu::TextureView>,
);
''','''    Option<wgpu::TextureView>,
    Option<wgpu::TextureView>,
);
'''))
ed(W+'draw.rs',('''    /// `marked`: in the main pass's part with the reactive target
    /// (post/reactive.rs). Returns the draw calls.
''','''    /// `marked`: in the main pass's part with the reactive target
    /// (post/reactive.rs); `gathered`: with the light the screen gathered
    /// for them ([`super::WaterFrame::gathered`]). Returns the draw calls.
'''),('''        features: Features,
        marked: bool,
    ) -> u32 {''','''        features: Features,
        marked: bool,
        gathered: bool,
    ) -> u32 {'''),('self.pipelines.lit(d.shape.geometry(), marked);','self.pipelines.lit(d.shape.geometry(), marked, gathered);'))
ed(W+'pipelines.rs',('''        wgsl!("water_foam.wgsl"),
        wgsl!("water_lamps.wgsl"),''','''        wgsl!("water_foam.wgsl"),
        wgsl!("water_gather.wgsl"),
        wgsl!("water_lamps.wgsl"),'''),
('''    /// [`MARKED`], with the reactive target beside the HDR one (`fs_marked`).
    pub lit: [[Lit; 2]; 2],
''','''    /// [`MARKED`], with the reactive target beside the HDR one (`fs_marked`);
    /// each gathering the field's light itself, then reading what the screen
    /// gathered (water_gather.wgsl).
    pub lit: [[[Lit; 2]; 2]; 2],
'''),("        let lit = |label: &'static str, geometry: Geometry, samples: u32| {","        let lit = |label: &'static str, geometry: Geometry, samples: u32, gathered: bool| {"),
('                let constants = features.constants(declared);\n','                let mut constants = features.constants(declared);\n                constants.push(("OG_WATER_GATHERED", f64::from(gathered)));\n'),
('                .map(|(label, g)| [samples, 1 | MARKED].map(|s| lit(label, g, s))),\n','                .map(|(label, g)| [samples, 1 | MARKED].map(|s| [false, true].map(|own| lit(label, g, s, own)))),\n'),
('''    /// with the reactive target.
    pub fn lit(&self, geometry: Geometry, marked: bool) -> &Lit {
        &self.lit[geometry as usize][usize::from(marked)]
''','''    /// with the reactive target; `gathered`: reading the light the screen
    /// gathered.
    pub fn lit(&self, geometry: Geometry, marked: bool, gathered: bool) -> &Lit {
        &self.lit[geometry as usize][usize::from(marked)][usize::from(gathered)]
'''),('self.lit.iter().flat_map(|[plain, _]| plain.each())','self.lit.iter().flat_map(|[plain, _]| plain).flat_map(Lit::each)'))
ed(W+'pipelines.rs',('[false, true].map(|own| lit(label, g, s, own))','[false, true].map(|gathered| lit(label, g, s, gathered))'))
ed(W+'prepare.rs',('''    pub under_depth: &'a wgpu::TextureView,
''','''    pub under_depth: &'a wgpu::TextureView,
    /// The irradiance field's light on the surfaces, where the frame
    /// gathered it on the screen (post/probe_light.rs `Surfaces::Water`).
    pub gathered: Option<&'a wgpu::TextureView>,
'''),('''    /// `marked`: its main pass draws them with the reactive target.
''','''    /// `marked`: its main pass draws them with the reactive target;
    /// `gathered`: with the light the screen gathered.
'''),('''        prepass: bool,
        marked: bool,
    ) {''','''        prepass: bool,
        marked: bool,
        gathered: bool,
    ) {'''),('self.pipelines.lit(geometry, marked).start(features);','''self.pipelines
                .lit(geometry, marked, gathered)
                .start(features);'''),
('''        let p = &self.pipelines;
        crate::deferred::warm_one(&[
            p.lit(Geometry::Clip, marked).full_for(features),
            p.lit(Geometry::Mesh, marked).full_for(features),
''','''        let p = &self.pipelines;
        let gathered = self.compute && features.contains(Features::GI);
        crate::deferred::warm_one(&[
            p.lit(Geometry::Clip, marked, gathered).full_for(features),
            p.lit(Geometry::Mesh, marked, gathered).full_for(features),
'''),('''                prepared.clip_grid.clone(),
            );
''','''                prepared.clip_grid.clone(),
                frame.gathered.cloned(),
            );
'''),('''                            clip_grid: prepared.clip_grid.as_ref(),
''','''                            clip_grid: prepared.clip_grid.as_ref(),
                            gathered: frame.gathered,
'''),('''                    p.clip_grid.clone(),
                );
''','''                    p.clip_grid.clone(),
                    None,
                );
'''),('''                                clip_grid: p.clip_grid.as_ref(),
''','''                                clip_grid: p.clip_grid.as_ref(),
                                gathered: None,
'''))
ed(B+'renderer/render/water_fluids.rs',('''                        planar: &reflection_views,
''','''                        gathered: self.graph.try_view(GraphTarget::WaterLight),
                        planar: &reflection_views,
'''))
ed(B+'renderer/render/pass_main.rs',('                x.draw(&mut pass, water_draws, self.frame_features, marked)\n','''                let gathered = self.graph.order().contains(&FramePass::WaterLight);
                x.draw(
                    &mut pass,
                    water_draws,
                    self.frame_features,
                    marked,
                    gathered,
                )
'''))
ed(B+'renderer/render/pass_probes.rs',('x.draw(&mut pass, water, self.frame_features, false)','x.draw(&mut pass, water, self.frame_features, false, false)'))
ed(B+'graph/nodes/prepare_effects.rs',('''                effects.prepass,
                self.marking.attached(),
''','''                effects.prepass,
                self.marking.attached(),
                effects.prepass && effects.water_light,
'''))
