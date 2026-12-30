//! Effect materials: one parameter set for the stylised and realistic VFX
//! look (Effekseer's, Genshin's, Hades'), shared by every effect surface:
//! particles (billboards, velocity-stretched and mesh particles), trails,
//! ribbons, beams and effect meshes ([`EffectMesh`]). An
//! [`EffectMaterial`] is an asset ([`crate::RenderScene::add_effect_material`])
//! a surface names; one without keeps its own fixed look, drawn exactly as
//! before.
//!
//! What it does to a fragment, in order (`shaders/effect.wgsl`):
//!
//! 1. **UVs.** The main texture, the mask, the erosion noise and the flow
//!    map each have their own [`EffectUv`]: tiling, offset, scroll per
//!    second, a turn per second about the centre and polar coordinates
//!    (u the angle, v the radius: rings, swirls, portals).
//! 2. **Flow.** A flow map's red and green (0.5 still) push the main UV,
//!    two phases crossfaded so it streams without stretching.
//! 3. **Colour.** The main texture (one channel as alpha with white, or
//!    rgba), through a gradient [`EffectMaterial::ramp`] when one is given
//!    (a greyscale texture coloured by its value: the stylised gradient
//!    map), times the surface's colour, the tint and the
//!    [`EffectMaterial::intensity`].
//! 4. **Mask, erosion, fresnel, soft depth** multiply the alpha: a mask
//!    texture; noise erosion (dissolve) that cuts where the noise falls
//!    under [`Erosion::amount`] with a soft border and a glowing edge; a
//!    fresnel fade by the angle to the eye (a rim, or soft silhouettes);
//!    a fade against the scene behind (particles and effect meshes).
//! 5. **A fragment hook**: a material shader asset ([`crate::MaterialShader`],
//!    hooks mode) whose `surface_color` (and `surface_emissive`, added to
//!    the colour) runs last with the material's parameters
//!    ([`EffectMaterial::params`]). It reads the life, the random value and
//!    the custom data through `effect_life()`, `effect_random()`,
//!    `effect_custom1()` and `effect_custom2()` (0 in a lit material).
//!
//! **Driven parameters.** The UV offset, the erosion amount, the intensity,
//! the alpha and eight custom numbers are [`EffectValue`]s: a constant, a
//! random range per particle, or a curve over the life. A particle's life
//! is its age over its lifetime; a strip's (trail, ribbon, beam) runs along
//! it, 0 at its start (a trail's head) to 1 at its end; an effect mesh's
//! is [`EffectMesh::life`]. The random value is the particle's own (its
//! spawn hash), a strip's seed or an effect mesh's. They are evaluated per
//! vertex, so a particle's are constant over it.
//!
//! **Deterministic, visual only.** Everything is a function of the
//! surface's life, its random value and the scene's clock (`frame.time`,
//! from the tick): nothing reads it back, and the simulation never sees it.

use crate::particles::MAX_CURVE_KEYS;
use crate::scene::TextureHandle;
pub use og_render_data::effect::*;

// ---------------------------------------------------------------------------
// GPU form.
// ---------------------------------------------------------------------------

/// `struct EffectDriver` in effect.wgsl: a driven value.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, bytemuck::Pod, bytemuck::Zeroable)]
pub(crate) struct DriverGpu {
    /// x: 0 constant (y), 1 random (y to z), 2 curve (w keys).
    head: [f32; 4],
    t: [[f32; 4]; 2],
    v: [[f32; 4]; 2],
}

/// `struct Effect` in effect.wgsl.
#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub(crate) struct EffectGpu {
    /// x: [`FLAG_ON`] and the rest, y: main channel, z: mask channel,
    /// w: noise channel.
    flags: [u32; 4],
    /// Per texture (main, mask, noise, flow): [tile, offset], then
    /// [scroll, rotation (rad/s), polar].
    uv: [[f32; 4]; 8],
    /// x: erosion softness, y: erosion edge, z: flow strength, w: flow speed.
    erosion: [f32; 4],
    edge_color: [f32; 4],
    /// x: fresnel power, y: strength, z: 1 inverted, w: mesh fade distance (negative: automatic).
    fresnel: [f32; 4],
    color: [f32; 4],
    /// x: ramp keys, y: flow channel.
    counts: [f32; 4],
    ramp_t: [[f32; 4]; 2],
    ramp_v: [[f32; 4]; MAX_CURVE_KEYS],
    drivers: [DriverGpu; EFFECT_DRIVERS],
    params: [[f32; 4]; EFFECT_PARAMS],
}

/// Bytes between effect uniform entries (a multiple of the 256-byte
/// dynamic offset alignment).
pub(crate) const EFFECT_STRIDE: u64 = 1792;
const _: () = assert!(std::mem::size_of::<EffectGpu>() as u64 <= EFFECT_STRIDE);

/// The material draws its own way at all (0: the surface's fixed look).
pub(crate) const FLAG_ON: u32 = 1;
/// The main texture is the material's (group 3), not the surface's.
pub(crate) const FLAG_MAIN: u32 = 2;
pub(crate) const FLAG_MASK: u32 = 4;
pub(crate) const FLAG_EROSION: u32 = 8;
/// The erosion reads its noise texture (else value noise).
pub(crate) const FLAG_NOISE: u32 = 16;
pub(crate) const FLAG_FLOW: u32 = 32;
pub(crate) const FLAG_FRESNEL: u32 = 64;
pub(crate) const FLAG_RAMP: u32 = 128;

fn uv_gpu(uv: &EffectUv) -> [[f32; 4]; 2] {
    [
        [uv.tile.x, uv.tile.y, uv.offset.x, uv.offset.y],
        [
            uv.scroll.x,
            uv.scroll.y,
            uv.rotation.to_radians(),
            f32::from(u8::from(uv.polar)),
        ],
    ]
}

fn driver_gpu(v: &EffectValue) -> DriverGpu {
    let mut d = DriverGpu::default();
    match v {
        EffectValue::Constant(c) => d.head = [0.0, *c, *c, 0.0],
        EffectValue::Random([a, b]) => d.head = [1.0, *a, *b, 0.0],
        EffectValue::Curve(c) => {
            let n = c.keys.len().min(MAX_CURVE_KEYS);
            d.head = [2.0, 0.0, 0.0, n as f32];
            for (i, (t, v)) in c.keys.iter().take(n).enumerate() {
                d.t[i / 4][i % 4] = *t;
                d.v[i / 4][i % 4] = *v;
            }
        }
    }
    d
}

impl EffectGpu {
    /// The entry of surfaces without a material: their fixed look.
    pub(crate) fn off() -> EffectGpu {
        bytemuck::Zeroable::zeroed()
    }

    pub(crate) fn of(m: &EffectMaterial) -> EffectGpu {
        let mut g = EffectGpu::off();
        let mut flags = FLAG_ON;
        if m.main.texture.is_some() {
            flags |= FLAG_MAIN;
        }
        let none = EffectTexture::default();
        let mask = m.mask.as_ref().filter(|t| t.texture.is_some());
        if mask.is_some() {
            flags |= FLAG_MASK;
        }
        let noise = m.erosion.as_ref().map(|e| &e.noise);
        if let Some(e) = &m.erosion {
            flags |= FLAG_EROSION;
            if e.noise.texture.is_some() {
                flags |= FLAG_NOISE;
            }
            g.erosion[0] = e.softness;
            g.erosion[1] = e.edge;
            g.edge_color = e.edge_color;
        }
        let flow = m.flow.as_ref().filter(|f| f.map.texture.is_some());
        if let Some(f) = flow {
            flags |= FLAG_FLOW;
            g.erosion[2] = f.strength;
            g.erosion[3] = f.speed;
        }
        if let Some(f) = m.fresnel {
            flags |= FLAG_FRESNEL;
            g.fresnel = [
                f.power,
                f.strength,
                f32::from(u8::from(f.invert)),
                m.soft_depth.unwrap_or(-1.0),
            ];
        } else {
            g.fresnel[3] = m.soft_depth.unwrap_or(-1.0);
        }
        if let Some(r) = &m.ramp {
            flags |= FLAG_RAMP;
            let n = r.keys.len().min(MAX_CURVE_KEYS);
            g.counts[0] = n as f32;
            for (i, (t, c)) in r.keys.iter().take(n).enumerate() {
                g.ramp_t[i / 4][i % 4] = *t;
                g.ramp_v[i] = *c;
            }
        }
        let textures = [
            &m.main,
            mask.unwrap_or(&none),
            noise.unwrap_or(&none),
            flow.map_or(&none, |f| &f.map),
        ];
        for (k, t) in textures.iter().enumerate() {
            let [a, b] = uv_gpu(&t.uv);
            g.uv[k * 2] = a;
            g.uv[k * 2 + 1] = b;
        }
        g.flags = [
            flags,
            m.main.channel.index(),
            mask.map_or(0, |t| t.channel.index()),
            noise.map_or(1, |t| t.channel.index()),
        ];
        g.counts[1] = flow.map_or(0, |f| f.map.channel.index()) as f32;
        g.color = m.color;
        for (d, v) in g.drivers.iter_mut().zip(m.drivers()) {
            *d = driver_gpu(v);
        }
        g.params = m.params;
        g
    }
}

pub(crate) const EFFECT_WGSL: &str = wgsl!("effect.wgsl");

/// The effect group's layout (group 3 of the particle and strip draws):
/// the materials' uniform entries, then the main, mask, noise and flow
/// textures and a repeating sampler.
pub(crate) fn group_layout(device: &wgpu::Device) -> wgpu::BindGroupLayout {
    let texture = |binding| wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable: true },
            view_dimension: wgpu::TextureViewDimension::D2,
            multisampled: false,
        },
        count: None,
    };
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("effect material"),
        entries: &[
            wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: true,
                    min_binding_size: wgpu::BufferSize::new(
                        std::mem::size_of::<EffectGpu>() as u64
                    ),
                },
                count: None,
            },
            texture(1),
            texture(2),
            texture(3),
            texture(4),
            wgpu::BindGroupLayoutEntry {
                binding: 5,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                // A streak of mist sees the air at its corners.
                binding: 6,
                visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: true },
                    view_dimension: wgpu::TextureViewDimension::D3,
                    multisampled: false,
                },
                count: None,
            },
            crate::froxel_light::layout_entry(8, wgpu::ShaderStages::FRAGMENT),
            // The noise of a medium's function (effect_noise.wgsl).
            crate::froxel_light::layout_entry(9, wgpu::ShaderStages::FRAGMENT),
        ],
    })
}

/// The hooks section of an effect draw module: the material hook contract
/// (`hooks.rs`'s `Hook`, the effect inputs) with `shader`'s `Params` read
/// from the effect entry's parameters, its code, and the built-in hooks it
/// leaves out (an effect runs `surface_color` and `surface_emissive`; it
/// draws no motion, so its previous parameters are the current ones).
/// Without a shader, the identities.
pub(crate) fn hooks_source(shader: Option<&crate::MaterialShader>) -> String {
    let (params, code) = shader.map_or((&[][..], ""), |s| (&s.params[..], &s.code[..]));
    crate::hooks::hook_functions_from(params, code, "effect.params", None)
}

/// Whether `material`'s hook reads the scene's depth (hooks.rs `effect_gap`):
/// the frame then keeps one.
pub(crate) fn reads_gap(scene: &crate::RenderScene, material: &EffectMaterial) -> bool {
    material
        .shader
        .and_then(|h| scene.shaders().get(h.index()))
        .is_some_and(|s| s.code.contains("effect_gap"))
}

/// Whether `material`'s hook fills its mesh with a medium (hooks.rs
/// `medium_at`).
pub(crate) fn fills(scene: &crate::RenderScene, material: &EffectMaterial) -> bool {
    material
        .shader
        .and_then(|h| scene.shaders().get(h.index()))
        .is_some_and(|s| crate::hooks::defines(&s.code, "medium_at"))
}

/// The renderer's effect materials this frame: their uniform entries
/// (entry 0 is the surfaces without one) and a bind group per material
/// over its textures (white where it has none), all at the effect group's
/// layout.
pub(crate) struct EffectRenderer {
    pub layout: wgpu::BindGroupLayout,
    /// Group 2 of the strips drawn from vertices (`ribbon.wgsl` `vs`):
    /// what a distortion reads, and the group of every other look.
    pub strip_layout: wgpu::BindGroupLayout,
    pub strip_group: wgpu::BindGroup,
    buffer: wgpu::Buffer,
    sampler: wgpu::Sampler,
    pub white: wgpu::TextureView,
    /// 1x1x1 identity 3D froxel fallback `(0, 0, 0, 1)` when volumetric fog is off.
    froxel_empty: wgpu::TextureView,
    /// Currently bound integrated 3D froxel volume (if any).
    froxel: Option<wgpu::TextureView>,
    /// The light grid (froxel_light.rs), once a frame made one.
    light: Option<wgpu::TextureView>,
    /// The noise of a medium's function, once a frame drew one.
    noise: Option<wgpu::TextureView>,
    /// By material index + 1 (0: none), each with the texture views it was
    /// made with: a material whose views are the same keeps its group.
    groups: Vec<([Option<wgpu::TextureView>; 4], wgpu::BindGroup)>,
    /// Reusable upload scratch buffer and last uploaded entries for dirty tracking.
    bytes: Vec<u8>,
    cached: Vec<EffectGpu>,
}

impl EffectRenderer {
    pub(crate) fn new(device: &wgpu::Device, queue: &wgpu::Queue) -> EffectRenderer {
        let layout = group_layout(device);
        let strip_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("strip scene"),
            entries: &crate::ribbons_gpu::scene_entries(),
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("effect material"),
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            // (A medium's noise is a volume.)
            address_mode_w: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            ..Default::default()
        });
        let white = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("effect white"),
            size: wgpu::Extent3d {
                width: 1,
                height: 1,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        crate::traffic::write_texture(
            queue,
            white.as_image_copy(),
            &[255; 4],
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(4),
                rows_per_image: None,
            },
            wgpu::Extent3d {
                width: 1,
                height: 1,
                depth_or_array_layers: 1,
            },
        );
        let white = white.create_view(&Default::default());
        let strip_group =
            crate::ribbons_gpu::strip_group(device, &strip_layout, None, [&white, &white]);
        let froxel_tex = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("effect froxel empty"),
            size: wgpu::Extent3d {
                width: 1,
                height: 1,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D3,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        crate::traffic::write_texture(
            queue,
            froxel_tex.as_image_copy(),
            &[0, 0, 0, 255],
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(4),
                rows_per_image: Some(1),
            },
            wgpu::Extent3d {
                width: 1,
                height: 1,
                depth_or_array_layers: 1,
            },
        );
        let froxel_empty = froxel_tex.create_view(&Default::default());
        let buffer = Self::buffer(device, EFFECT_STRIDE);
        crate::traffic::write_buffer(queue, &buffer, 0, bytemuck::bytes_of(&EffectGpu::off()));
        let mut r = EffectRenderer {
            layout,
            strip_layout,
            strip_group,
            buffer,
            sampler,
            white,
            froxel_empty,
            froxel: None,
            light: None,
            noise: None,
            groups: Vec::new(),
            bytes: Vec::new(),
            cached: Vec::new(),
        };
        let none = r.group(device, [None; 4]);
        r.groups.push((Default::default(), none));
        r
    }

    fn buffer(device: &wgpu::Device, size: u64) -> wgpu::Buffer {
        crate::traffic::create_buffer(
            device,
            &wgpu::BufferDescriptor {
                label: Some("effect materials"),
                size,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            },
        )
    }

    fn group(
        &self,
        device: &wgpu::Device,
        views: [Option<&wgpu::TextureView>; 4],
    ) -> wgpu::BindGroup {
        let view = |i: usize| wgpu::BindingResource::TextureView(views[i].unwrap_or(&self.white));
        let froxel = self.froxel.as_ref().unwrap_or(&self.froxel_empty);
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("effect material"),
            layout: &self.layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                        buffer: &self.buffer,
                        offset: 0,
                        size: wgpu::BufferSize::new(std::mem::size_of::<EffectGpu>() as u64),
                    }),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: view(0),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: view(1),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: view(2),
                },
                wgpu::BindGroupEntry {
                    binding: 4,
                    resource: view(3),
                },
                wgpu::BindGroupEntry {
                    binding: 5,
                    resource: wgpu::BindingResource::Sampler(&self.sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 6,
                    resource: wgpu::BindingResource::TextureView(froxel),
                },
                wgpu::BindGroupEntry {
                    binding: 8,
                    resource: wgpu::BindingResource::TextureView(
                        self.light.as_ref().unwrap_or(&self.froxel_empty),
                    ),
                },
                wgpu::BindGroupEntry {
                    binding: 9,
                    resource: wgpu::BindingResource::TextureView(
                        self.noise.as_ref().unwrap_or(&self.froxel_empty),
                    ),
                },
            ],
        })
    }

    /// Binds the integrated 3D volumetric froxel texture into every cached
    /// effect group when its view changes (rebuilding only on first creation or
    /// froxel slice-count change).
    pub(crate) fn set_froxel(
        &mut self,
        device: &wgpu::Device,
        froxel: Option<&wgpu::TextureView>,
        light: Option<&wgpu::TextureView>,
        noise: Option<&wgpu::TextureView>,
    ) {
        // (Kept once made: a medium that comes and goes makes no group again.)
        let noise = noise.or(self.noise.as_ref()).cloned();
        if self.froxel.as_ref() == froxel && self.light.as_ref() == light && self.noise == noise {
            return;
        }
        self.noise = noise;
        self.froxel = froxel.cloned();
        self.light = light.cloned();
        let rebuilt: Vec<_> = self
            .groups
            .iter()
            .map(|(views, _)| {
                let refs = [
                    views[0].as_ref(),
                    views[1].as_ref(),
                    views[2].as_ref(),
                    views[3].as_ref(),
                ];
                (views.clone(), self.group(device, refs))
            })
            .collect();
        self.groups = rebuilt;
    }

    /// Writes the scene's materials and makes the groups of those whose
    /// texture views changed (all of them when the buffer grows), checking
    /// every texture and hook they name. Only uploads when an entry changed.
    pub(crate) fn prepare<'v>(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        materials: &[EffectMaterial],
        shaders: &[crate::MaterialShader],
        view: impl Fn(TextureHandle) -> Option<&'v wgpu::TextureView>,
    ) -> Result<(), crate::RenderError> {
        self.groups.truncate(materials.len() + 1);
        if materials.is_empty() {
            self.cached.clear();
            return Ok(());
        }
        let size = EFFECT_STRIDE * (materials.len() as u64 + 1);
        let mut dirty = self.cached.len() != materials.len();
        if size > self.buffer.size() {
            // Every group binds the buffer: none is kept.
            self.buffer = Self::buffer(device, size.next_power_of_two());
            let none = self.group(device, [None; 4]);
            self.groups.clear();
            self.groups.push((Default::default(), none));
            self.cached.clear();
            dirty = true;
        }
        self.cached.resize(materials.len(), EffectGpu::off());
        for (i, m) in materials.iter().enumerate() {
            let bad = |why: String| {
                crate::RenderError::InvalidData(format!("effect material {i}: {why}"))
            };
            m.validate().map_err(bad)?;
            if let Some(s) = m.shader {
                match shaders.get(s.index()) {
                    Some(sh) if sh.mode == crate::ShaderMode::Hooks => {}
                    Some(_) => return Err(bad("its shader is a full shader, not hooks".into())),
                    None => {
                        return Err(crate::RenderError::InvalidHandle(format!(
                            "effect material {i}: shader {}",
                            s.index()
                        )));
                    }
                }
            }
            let g = EffectGpu::of(m);
            if bytemuck::bytes_of(&self.cached[i]) != bytemuck::bytes_of(&g) {
                self.cached[i] = g;
                dirty = true;
            }
            let mut views = [None; 4];
            for (slot, t) in views.iter_mut().zip(m.texture_slots()) {
                if let Some(t) = t {
                    *slot = Some(view(t).ok_or_else(|| {
                        crate::RenderError::InvalidHandle(format!(
                            "effect material {i}: texture {}",
                            t.index()
                        ))
                    })?);
                }
            }
            let kept = self
                .groups
                .get(i + 1)
                .is_some_and(|(made, _)| made.iter().zip(views).all(|(a, b)| a.as_ref() == b));
            if !kept {
                let group = self.group(device, views);
                let entry = (views.map(|v| v.cloned()), group);
                match self.groups.get_mut(i + 1) {
                    Some(g) => *g = entry,
                    None => self.groups.push(entry),
                }
            }
        }
        if dirty {
            self.bytes.clear();
            self.bytes.resize(size as usize, 0);
            for (i, g) in self.cached.iter().enumerate() {
                let at = (i + 1) * EFFECT_STRIDE as usize;
                self.bytes[at..at + std::mem::size_of::<EffectGpu>()]
                    .copy_from_slice(bytemuck::bytes_of(g));
            }
            crate::traffic::write_buffer(queue, &self.buffer, 0, &self.bytes);
        }
        Ok(())
    }

    /// The group and dynamic offset a surface with `material` binds.
    pub(crate) fn bind(&self, material: Option<EffectMaterialHandle>) -> (&wgpu::BindGroup, u32) {
        let i = material.map_or(0, |m| m.index() + 1);
        match self.groups.get(i) {
            Some((_, g)) => (g, (i as u64 * EFFECT_STRIDE) as u32),
            None => (&self.groups[0].1, 0),
        }
    }
}
