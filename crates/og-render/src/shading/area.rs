//! Area lights and light cookies.
//!
//! A [`crate::LightKind::Rect`] light is clustered with the point and spot
//! lights and shaded by area.wgsl with linearly transformed cosines (the
//! GGX fit of Heitz, Dupuy, Hill and Neubelt's `ltc_code`, BSD-licensed,
//! `third_party/ltc`, resampled from 64 × 64 to 32 × 32 half floats so the
//! table is one 16 KiB uniform: frame binding 11, no texture slot taken
//! from the lit pipelines). Its record in the light table:
//! `color_kind.w` -1 one-sided, -2 two-sided; the half-width vector in
//! `direction_slot.xyz` and its first shadow view in `.w` (-1: none); the
//! half-height in `cone.xyz`. A rect light with `cast_shadows` takes one
//! tile of the shadow atlas (its back a second when two-sided): a
//! [`RECT_SHADOW_FOV`] perspective view from its centre along its normal,
//! counted in the shadowed lights' budget. shadow_local.wgsl's
//! `light_visibility` reads it through the surface pipeline's filter. The
//! layered filter spreads each blocker band by the penumbra the rectangle's
//! larger half side casts beyond it. The view
//! is from the centre, so a caster close to a large panel is shadowed as
//! from its centre with the penumbra widened by the panel's extent, not by
//! its true view of each part of the panel.
//! Terrain, scattered copies and the 3D fluid light them the same way
//! through area.wgsl's `surface_local_light` (with the points' and spots'
//! cookies).
//!
//! Cookies ([`LightCookie`]) take layers of their own RGBA8 array (frame
//! binding 13, `light_cookies`, read with the IBL sampler): one layer per
//! spot cookie, six faces per point cookie (the texture is six square faces
//! stacked top to bottom, +X, -X, +Y, -Y, +Z, -Z). A spot carries its layer
//! in `color_kind.w` (2 + layer), a point its first face in `cone.y`
//! (-(layer + 1)). At most [`MAX_COOKIE_LAYERS`] layers: cookies past them
//! are not drawn. The array is one texel until a scene first has a cookie.

use crate::frame::LightGpu;
use crate::scene::{LightKind, RenderScene, TextureHandle};

/// A light's cookie: the light by index into [`RenderScene::lights`] and
/// the texture projected from it (a point light's: six faces stacked).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LightCookie {
    pub light: usize,
    pub texture: TextureHandle,
}

/// The field of view (degrees) of a shadowed rect light's shadow view from
/// its centre along its normal: a rect emits into a hemisphere, which a
/// perspective view cannot hold; past 75° from the normal the light falls
/// with the cosine to a quarter and the receivers there stay unshadowed.
pub const RECT_SHADOW_FOV: f32 = 150.0;

/// The most layers cookies take.
pub const MAX_COOKIE_LAYERS: usize = 24;
/// A cookie layer's side in texels.
const COOKIE_SIZE: u32 = 512;
/// The cookies' format: their linear colour.
const COOKIE_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

const LTC: &[u8; 16384] = include_bytes!("../../../../third_party/ltc/ltc32.bin");

/// The LTC table's uniform buffer (frame binding 11).
pub(crate) fn ltc_buffer(device: &wgpu::Device, queue: &wgpu::Queue) -> wgpu::Buffer {
    crate::buffer_init(
        device,
        queue,
        &wgpu::util::BufferInitDescriptor {
            label: Some("ltc table"),
            contents: LTC,
            usage: wgpu::BufferUsages::UNIFORM,
        },
    )
}

pub(crate) fn ltc_layout_entry() -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding: 9,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Uniform,
            has_dynamic_offset: false,
            min_binding_size: None,
        },
        count: None,
    }
}

/// One cookie's place in the cookie array.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Placed {
    texture: TextureHandle,
    point: bool,
    /// Its first layer.
    offset: u32,
    /// The uploaded revision its layers were written from: another than the
    /// scene's while the texture waits for its upload.
    revision: u64,
}

/// The cookies' array, those placed in it, and the pass that writes them:
/// a fullscreen triangle per face sampling the texture as the renderer
/// uploaded it (RGBA8 or a compressed format alike), its colour linear (an
/// sRGB texture is sampled through its sRGB format).
pub(crate) struct Cookies {
    placed: Vec<Placed>,
    pipeline: Option<(wgpu::RenderPipeline, wgpu::BindGroupLayout, wgpu::Sampler)>,
    /// The array (one white texel until a cookie is drawn), bound whole,
    /// and a view per layer.
    pub(crate) view: wgpu::TextureView,
    layers: Vec<wgpu::TextureView>,
}

/// The cookie array of `side` texels and `count` layers, its whole view and
/// one per layer.
fn cookie_array(
    device: &wgpu::Device,
    side: u32,
    count: u32,
) -> (wgpu::Texture, wgpu::TextureView, Vec<wgpu::TextureView>) {
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("light cookies"),
        size: wgpu::Extent3d {
            width: side,
            height: side,
            depth_or_array_layers: count,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: COOKIE_FORMAT,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT
            | wgpu::TextureUsages::TEXTURE_BINDING
            | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
        texture_binding_view_dimension: Some(wgpu::TextureViewDimension::D2Array),
    });
    let view = texture.create_view(&wgpu::TextureViewDescriptor {
        label: Some("light cookies"),
        dimension: Some(wgpu::TextureViewDimension::D2Array),
        ..Default::default()
    });
    let layers = (0..count)
        .map(|layer| {
            texture.create_view(&wgpu::TextureViewDescriptor {
                label: Some("light cookie"),
                dimension: Some(wgpu::TextureViewDimension::D2),
                base_array_layer: layer,
                array_layer_count: Some(1),
                ..Default::default()
            })
        })
        .collect();
    (texture, view, layers)
}

/// The frame layout's entry of the cookie array (binding 13).
pub(crate) fn cookie_layout_entry(stages: wgpu::ShaderStages) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding: 13,
        visibility: stages,
        ty: wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable: true },
            view_dimension: wgpu::TextureViewDimension::D2Array,
            multisampled: false,
        },
        count: None,
    }
}

/// Whether a cookie's light takes one (spot) or six (point) layers.
fn faces(scene: &RenderScene, c: &LightCookie) -> Option<u32> {
    match scene.lighting.lights.get(c.light)?.kind {
        LightKind::Point => Some(6),
        LightKind::Spot { .. } => Some(1),
        LightKind::Rect { .. } => None,
    }
}

/// The cookie pass's WGSL (validated with the others, shaders.rs).
pub(crate) fn cookie_source() -> String {
    format!("{}{}", crate::post::FULLSCREEN_WGSL, wgsl!("cookie.wgsl"))
}

/// What a scene's cookies take of the [`MAX_COOKIE_LAYERS`] layers
/// ([`cookie_layers`]): one per distinct spot cookie texture, six per
/// distinct point cookie texture, in the order of
/// [`RenderScene::light_cookies`].
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CookieLayers {
    /// The layers drawn (at most [`MAX_COOKIE_LAYERS`]).
    pub drawn: u32,
    /// The layers every cookie would take.
    pub asked: u32,
    /// The lights (by index into [`RenderScene::lights`]) whose cookie did
    /// not fit: they shine without it.
    pub left_out: Vec<usize>,
}

/// The layers this scene's cookies take and the lights whose cookie is left
/// out past [`MAX_COOKIE_LAYERS`] (a cookie shared by several lights takes
/// its layers once).
pub fn cookie_layers(scene: &RenderScene) -> CookieLayers {
    let mut seen: Vec<(TextureHandle, bool, bool)> = Vec::new();
    let mut out = CookieLayers::default();
    for c in &scene.lighting.light_cookies {
        let Some(need) = faces(scene, c) else {
            continue;
        };
        if c.texture.index() >= scene.texture_count() {
            continue;
        }
        let point = need == 6;
        if let Some(&(.., fits)) = seen.iter().find(|s| s.0 == c.texture && s.1 == point) {
            if !fits {
                out.left_out.push(c.light);
            }
            continue;
        }
        out.asked += need;
        let fits = out.drawn + need <= MAX_COOKIE_LAYERS as u32;
        if fits {
            out.drawn += need;
        } else {
            out.left_out.push(c.light);
        }
        seen.push((c.texture, point, fits));
    }
    out
}

impl Cookies {
    /// The one-texel array a scene without cookies binds (white).
    pub(crate) fn new(device: &wgpu::Device, queue: &wgpu::Queue) -> Cookies {
        let (texture, view, layers) = cookie_array(device, 1, 1);
        crate::traffic::write_texture(
            queue,
            texture.as_image_copy(),
            &[255u8; 4],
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
        Cookies {
            placed: Vec::new(),
            pipeline: None,
            view,
            layers,
        }
    }

    fn ensure(&mut self, device: &wgpu::Device) {
        if self.pipeline.is_some() {
            return;
        }
        let fragment = wgpu::ShaderStages::FRAGMENT;
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("cookie"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: fragment,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: fragment,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: fragment,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let module = crate::shader(device, "cookie", cookie_source());
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("cookie"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let pipeline = crate::traffic::create_render_pipeline(
            device,
            &wgpu::RenderPipelineDescriptor {
                label: Some("cookie"),
                layout: Some(&pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &module,
                    entry_point: Some("vs"),
                    compilation_options: Default::default(),
                    buffers: &[],
                },
                primitive: Default::default(),
                depth_stencil: None,
                multisample: Default::default(),
                fragment: Some(wgpu::FragmentState {
                    module: &module,
                    entry_point: Some("fs_cookie"),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: COOKIE_FORMAT,
                        blend: None,
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                multiview_mask: None,
                cache: crate::pipeline_cache::of(device).as_ref(),
            },
        );
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("cookie"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        self.pipeline = Some((pipeline, layout, sampler));
    }

    /// Makes the array at its full size the first time a scene has a
    /// cookie: answers true then, as the frame groups bind it (before they
    /// are made for the frame).
    pub fn fit(&mut self, device: &wgpu::Device, scene: &RenderScene) -> bool {
        if scene.lighting.light_cookies.is_empty() || self.layers.len() >= MAX_COOKIE_LAYERS {
            return false;
        }
        let (_, whole, layers) = cookie_array(device, COOKIE_SIZE, MAX_COOKIE_LAYERS as u32);
        self.view = whole;
        self.layers = layers;
        self.placed.clear();
        true
    }

    /// Places this frame's cookies in the array ([`Self::fit`] made it)
    /// and writes those not already there; `uploaded` is a scene texture as
    /// it is on the GPU, its view and the revision that shows. A texture the
    /// upload budget puts off is written from its stand-in and again once it
    /// is up.
    pub fn prepare<'a>(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        scene: &RenderScene,
        uploaded: impl Fn(TextureHandle) -> Option<(&'a wgpu::TextureView, u64)>,
    ) {
        if scene.lighting.light_cookies.is_empty() || self.layers.len() < MAX_COOKIE_LAYERS {
            return;
        }
        let mut placed: Vec<Placed> = Vec::new();
        let mut writes: Vec<(&wgpu::TextureView, u32, u32)> = Vec::new();
        let mut next = 0u32;
        for c in &scene.lighting.light_cookies {
            let Some(need) = faces(scene, c) else {
                continue;
            };
            let point = need == 6;
            if placed
                .iter()
                .any(|p| p.texture == c.texture && p.point == point)
            {
                continue;
            }
            let Some((view, revision)) = uploaded(c.texture) else {
                continue;
            };
            if next + need > MAX_COOKIE_LAYERS as u32 {
                continue;
            }
            let p = Placed {
                texture: c.texture,
                point,
                offset: next,
                revision,
            };
            next += need;
            if !self.placed.contains(&p) {
                writes.push((view, p.offset, need));
            }
            placed.push(p);
        }
        self.placed = placed;
        if writes.is_empty() {
            return;
        }
        self.ensure(device);
        let (pipeline, layout, sampler) = self.pipeline.as_ref().expect("made above");
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("cookies"),
        });
        for (source, first, faces) in writes {
            for face in 0..faces {
                let Some(target) = self.layers.get((first + face) as usize) else {
                    continue;
                };
                let face_uniform = crate::buffer_init(
                    device,
                    queue,
                    &wgpu::util::BufferInitDescriptor {
                        label: Some("cookie face"),
                        contents: bytemuck::cast_slice(&[face as f32, faces as f32, 0.0, 0.0]),
                        usage: wgpu::BufferUsages::UNIFORM,
                    },
                );
                let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("cookie"),
                    layout,
                    entries: &[
                        wgpu::BindGroupEntry {
                            binding: 0,
                            resource: face_uniform.as_entire_binding(),
                        },
                        wgpu::BindGroupEntry {
                            binding: 1,
                            resource: wgpu::BindingResource::TextureView(source),
                        },
                        wgpu::BindGroupEntry {
                            binding: 2,
                            resource: wgpu::BindingResource::Sampler(sampler),
                        },
                    ],
                });
                let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("cookie"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: target,
                        depth_slice: None,
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                            store: wgpu::StoreOp::Store,
                        },
                    })],
                    ..Default::default()
                });
                pass.set_pipeline(pipeline);
                pass.set_bind_group(0, &group, &[]);
                pass.draw(0..3, 0..1);
            }
        }
        queue.submit(Some(encoder.finish()));
    }

    /// Marks the records of lights with a placed cookie (`kept`: the
    /// scene's light index of each record) with their layers.
    pub fn patch(&self, scene: &RenderScene, kept: &[usize], gpu: &mut [LightGpu]) {
        if self.placed.is_empty() {
            return;
        }
        for c in &scene.lighting.light_cookies {
            let Some(k) = kept.iter().position(|&i| i == c.light) else {
                continue;
            };
            let point = matches!(scene.lighting.lights[c.light].kind, LightKind::Point);
            let Some(p) = self
                .placed
                .iter()
                .find(|p| p.texture == c.texture && p.point == point)
            else {
                continue;
            };
            let layer = p.offset as f32;
            let g = &mut gpu[k];
            if point {
                g.cone[1] = -(layer + 1.0);
            } else {
                g.color_kind[3] = 2.0 + layer;
            }
        }
    }
}

/// A rect light's record (`frame::local_lights`).
pub(crate) fn rect_record(
    position: glam::Vec3,
    range: f32,
    radiance: glam::Vec3,
    half_width: glam::Vec3,
    half_height: glam::Vec3,
    two_sided: bool,
    slot: f32,
) -> LightGpu {
    LightGpu {
        position_range: position.extend(range).to_array(),
        color_kind: radiance
            .extend(if two_sided { -2.0 } else { -1.0 })
            .to_array(),
        direction_slot: half_width.extend(slot).to_array(),
        cone: half_height.extend(0.0).to_array(),
        source: [0.0; 4],
    }
}
