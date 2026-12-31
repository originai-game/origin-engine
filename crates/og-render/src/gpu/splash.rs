//! A native window's loading screen: what the web shell's splash shows
//! (packages/engine/shell/brand.ts `bootMark`), the engine's mark on ink,
//! filled clockwise as far as the opening scene is ready. Its hub breathes, so
//! a compile that takes ten seconds does not look like a hang.

/// The mark's coverage, 8 bits a texel (packages/engine/shell/brand/origin-mark.svg).
const MARK: &[u8; (SIDE * SIDE) as usize] = include_bytes!("mark-144.r8");
const SIDE: u32 = 144;
/// How wide the mark is drawn, in CSS px (shell.css `.og-boot-mark`).
const WIDE: f32 = 72.0;

const SHADER: &str = "
struct Look { origin: vec2f, wide: f32, done: f32, breath: f32, linear_out: f32, pad: vec2f }
@group(0) @binding(0) var<uniform> look: Look;
@group(0) @binding(1) var mark: texture_2d<f32>;
@group(0) @binding(2) var smooth_sampler: sampler;

@vertex fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4f {
    return vec4f(f32(i & 1u) * 4.0 - 1.0, f32(i >> 1u) * 4.0 - 1.0, 0.0, 1.0);
}

@fragment fn fs(@builtin(position) at: vec4f) -> @location(0) vec4f {
    let uv = (at.xy - look.origin) / look.wide;
    let p = uv - 0.5;
    let covered = textureSampleLevel(mark, smooth_sampler, clamp(uv, vec2f(0.0), vec2f(1.0)), 0.0).r
        * f32(all(uv > vec2f(0.0)) && all(uv < vec2f(1.0)));
    // Clockwise from where the web's wipe starts, 10 degrees before the top.
    let turn = fract((atan2(p.y, p.x) / 6.2831853) + 100.0 / 360.0);
    var shown = select(0.16, 1.0, turn < look.done);
    if length(p) < 0.165 { shown = look.breath; }
    let ink = vec3f(20.0, 22.0, 27.0) / 255.0;
    let c = mix(ink, vec3f(1.0), covered * shown);
    let lin = select(pow((c + 0.055) / 1.055, vec3f(2.4)), c / 12.92, c <= vec3f(0.04045));
    return vec4f(select(c, lin, look.linear_out > 0.5), 1.0);
}";

/// The loading screen on one device, for one surface format.
pub(crate) struct Splash {
    format: wgpu::TextureFormat,
    pipeline: wgpu::RenderPipeline,
    look: wgpu::Buffer,
    group: wgpu::BindGroup,
    since: std::time::Instant,
}

impl Splash {
    fn new(device: &wgpu::Device, queue: &wgpu::Queue, format: wgpu::TextureFormat) -> Self {
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("splash"),
            source: wgpu::ShaderSource::Wgsl(SHADER.into()),
        });
        let pipeline = crate::traffic::create_render_pipeline(
            device,
            &wgpu::RenderPipelineDescriptor {
                label: Some("splash"),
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
            width: SIDE,
            height: SIDE,
            depth_or_array_layers: 1,
        };
        let mark = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("splash mark"),
            size,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::R8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            texture_binding_view_dimension: None,
            view_formats: &[],
        });
        let layout = wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(SIDE),
            rows_per_image: None,
        };
        crate::traffic::write_texture(queue, mark.as_image_copy(), MARK, layout, size);
        let look = crate::traffic::create_buffer(
            device,
            &wgpu::BufferDescriptor {
                label: Some("splash look"),
                size: 32,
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
            label: Some("splash"),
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
        Splash {
            format,
            pipeline,
            look,
            group,
            since: std::time::Instant::now(),
        }
    }

    /// Draws it over a window's frame, `done` of 1 ready, `scale` device
    /// pixels to a CSS px. `kept`: this device's, made at the first call.
    pub(crate) fn draw(
        kept: &mut Option<Splash>,
        (device, queue): (&wgpu::Device, &wgpu::Queue),
        encoder: &mut wgpu::CommandEncoder,
        to: &wgpu::TextureView,
        (done, scale): (f32, f32),
    ) {
        let format = to.texture().format();
        let s = match kept {
            Some(s) if s.format == format => s,
            _ => kept.insert(Splash::new(device, queue, format)),
        };
        let size = to.texture().size();
        let wide = WIDE * scale;
        let breath = 0.75 + 0.25 * (s.since.elapsed().as_secs_f32() * 3.0).cos();
        let linear = format.has_srgb_suffix() || format == wgpu::TextureFormat::Rgba16Float;
        let look = [
            (size.width as f32 - wide) * 0.5,
            (size.height as f32 - wide) * 0.5,
            wide,
            done,
            breath,
            f32::from(u8::from(linear)),
            0.0,
            0.0,
        ];
        let bytes: Vec<u8> = look.iter().flat_map(|v| v.to_le_bytes()).collect();
        crate::traffic::write_buffer(queue, &s.look, 0, &bytes);
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("splash"),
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
