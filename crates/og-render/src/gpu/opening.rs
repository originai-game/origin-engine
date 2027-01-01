//! A native window before the game's own loading screen can be drawn: what the
//! web page shows then (shell.css `#og-boot`), the ground and image of
//! project.ts `publish.loading` and a thin line as far as the game is ready.
//! The engine's default screen (`@origingame/engine` ui/loading-screen.tsx)
//! draws the same, so the change from this to it is not seen.

/// What it shows: nothing of the engine's.
#[derive(Clone, Debug, PartialEq)]
pub struct OpeningLook {
    /// The ground, sRGB.
    pub ground: [u8; 3],
    /// The image, drawn to cover the window from its centre.
    pub image: Option<std::sync::Arc<Picture>>,
}

impl Default for OpeningLook {
    fn default() -> Self {
        OpeningLook {
            ground: [0x14, 0x16, 0x1b],
            image: None,
        }
    }
}

/// A decoded image: sRGB RGBA, rows from the top.
#[derive(Debug, PartialEq)]
pub struct Picture {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

/// The line in a window of `w` by `h` CSS px: its left, its middle above the
/// bottom, its length and its thickness (ui/loading-screen.tsx, whose
/// `short:` and `phone:` these are).
fn line(w: f32, h: f32) -> [f32; 4] {
    let (left, up) = match () {
        _ if h < 500.0 => (32.0, 36.0),
        _ if w.min(h) < 600.0 => (24.0, 52.0),
        _ => (48.0, 60.0),
    };
    [left, up, 256.0, 2.0]
}

const SHADER: &str = "
struct Look { ground: vec4f, size: vec2f, cover: vec2f, line: vec4f, done: f32, ink: f32, linear_out: f32, pad: f32 }
@group(0) @binding(0) var<uniform> look: Look;
@group(0) @binding(1) var picture: texture_2d<f32>;
@group(0) @binding(2) var smooth_sampler: sampler;

@vertex fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4f {
    return vec4f(f32(i & 1u) * 4.0 - 1.0, f32(i >> 1u) * 4.0 - 1.0, 0.0, 1.0);
}

@fragment fn fs(@builtin(position) at: vec4f) -> @location(0) vec4f {
    let uv = (at.xy / look.size - 0.5) * look.cover + 0.5;
    let p = textureSampleLevel(picture, smooth_sampler, uv, 0.0);
    var c = mix(look.ground.rgb, p.rgb, p.a * look.ground.a);
    let l = at.xy - look.line.xy;
    if all(l >= vec2f(0.0)) && all(l < look.line.zw) {
        c = mix(c, vec3f(look.ink), select(0.25, 1.0, l.x < look.line.z * look.done));
    }
    let lin = select(pow((c + 0.055) / 1.055, vec3f(2.4)), c / 12.92, c <= vec3f(0.04045));
    return vec4f(select(c, lin, look.linear_out > 0.5), 1.0);
}";

/// It on one device, for one surface format.
pub(crate) struct Opening {
    format: wgpu::TextureFormat,
    pipeline: wgpu::RenderPipeline,
    look: wgpu::Buffer,
    group: wgpu::BindGroup,
    shown: OpeningLook,
}

impl Opening {
    fn new(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        format: wgpu::TextureFormat,
        shown: &OpeningLook,
    ) -> Self {
        let clear = Picture {
            width: 1,
            height: 1,
            rgba: vec![0; 4],
        };
        let picture = shown.image.as_deref().unwrap_or(&clear);
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("opening"),
            source: wgpu::ShaderSource::Wgsl(SHADER.into()),
        });
        let pipeline = crate::traffic::create_render_pipeline(
            device,
            &wgpu::RenderPipelineDescriptor {
                label: Some("opening"),
                layout: None,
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
                    entry_point: Some("fs"),
                    compilation_options: Default::default(),
                    targets: &[Some(format.into())],
                }),
                multiview_mask: None,
                cache: None,
            },
        );
        let size = wgpu::Extent3d {
            width: picture.width,
            height: picture.height,
            depth_or_array_layers: 1,
        };
        let mark = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("opening image"),
            size,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            texture_binding_view_dimension: None,
            view_formats: &[],
        });
        let layout = wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(picture.width * 4),
            rows_per_image: None,
        };
        crate::traffic::write_texture(queue, mark.as_image_copy(), &picture.rgba, layout, size);
        let look = crate::traffic::create_buffer(
            device,
            &wgpu::BufferDescriptor {
                label: Some("opening look"),
                size: 64,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            },
        );
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("opening"),
            layout: &pipeline.get_bind_group_layout(0),
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: look.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(
                        &mark.create_view(&Default::default()),
                    ),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::Sampler(&sampler),
                },
            ],
        });
        Opening {
            format,
            pipeline,
            look,
            group,
            shown: shown.clone(),
        }
    }

    /// Draws it over a window's frame, `done` of 1 ready, `scale` device
    /// pixels to a CSS px. `kept`: this device's, made at the first call.
    pub(crate) fn draw(
        kept: &mut Option<Opening>,
        (device, queue): (&wgpu::Device, &wgpu::Queue),
        encoder: &mut wgpu::CommandEncoder,
        to: &wgpu::TextureView,
        shown: &OpeningLook,
        (done, scale): (f32, f32),
    ) {
        let format = to.texture().format();
        let s = match kept {
            Some(s) if s.format == format && s.shown == *shown => s,
            _ => kept.insert(Opening::new(device, queue, format, shown)),
        };
        let size = to.texture().size();
        let (w, h) = (size.width as f32, size.height as f32);
        let linear = format.has_srgb_suffix() || format == wgpu::TextureFormat::Rgba16Float;
        // `object-cover`: the picture's shorter side fills the window.
        let cover = shown.image.as_ref().map_or([1.0, 1.0], |i| {
            let wider = (w / h) / (i.width as f32 / i.height as f32);
            [wider.min(1.0), (1.0 / wider).min(1.0)]
        });
        let [r, g, b] = shown.ground.map(|c| f32::from(c) / 255.0);
        let light = 0.2126 * r + 0.7152 * g + 0.0722 * b > 0.55;
        let [left, up, long, thick] = line(w / scale, h / scale).map(|v| v * scale);
        #[rustfmt::skip]
        let look: [f32; 16] = [
            r, g, b, f32::from(u8::from(shown.image.is_some())),
            w, h, cover[0], cover[1],
            left, (h - up - thick * 0.5).round(), long, thick.max(1.0),
            done, f32::from(u8::from(!light)), f32::from(u8::from(linear)), 0.0,
        ];
        let bytes: Vec<u8> = look.iter().flat_map(|v| v.to_le_bytes()).collect();
        crate::traffic::write_buffer(queue, &s.look, 0, &bytes);
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("opening"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: to,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                    store: wgpu::StoreOp::Store,
                },
            })],
            ..Default::default()
        });
        pass.set_pipeline(&s.pipeline);
        pass.set_bind_group(0, &s.group, &[]);
        pass.draw(0..3, 0..1);
    }
}
