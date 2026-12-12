//! Optional `wgpu` compute path-tracing backend for [`crate::BakeProfile::PreviewGpu`].
//!
//! Compiles only under the `gpu-preview` feature so [`crate::BakeProfile::CanonicalCpu`]
//! stays strictly zero-GPU. Falls back cleanly to CPU (`None`) when `OG_RENDERER=none`,
//! when no hardware adapter is available, or when a scene buffer exceeds device limits.

use crate::atrous::WelfordLuma;
use crate::scene::Scene;
use crate::sky::SkyModel;
use crate::trace::Tracer;
use bytemuck::{Pod, Zeroable};
use glam::{Vec2, Vec3};
use og_render_data::light::{LightKind, LightMobility, spot_cone};
use std::sync::mpsc;
use std::time::Instant;

const SHADER_SOURCE: &str = include_str!("../shaders/bake_trace.wgsl");
const WORKGROUP_SIZE: u32 = 64;
const DISPATCH_CHUNK: usize = 65_536;
const INVALID_U32: u32 = 0xFFFF_FFFF;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct TraceParamsGpu {
    counts0: [u32; 4],
    counts1: [u32; 4],
    counts2: [u32; 4],
    misc: [f32; 4],
    sky_info: [u32; 4],
    sky_p0: [f32; 4],
    sky_p1: [f32; 4],
    sky_p2: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct BvhNodeGpu {
    min_first: [f32; 4],
    max_count: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct TriGpu {
    p0_base_img: [f32; 4],
    e1_em_img: [f32; 4],
    e2_pdf: [f32; 4],
    n0_flags: [f32; 4],
    n1_alpha: [f32; 4],
    n2_op: [f32; 4],
    albedo_pad: [f32; 4],
    emissive_pad: [f32; 4],
    uv0: [f32; 4],
    uv1: [f32; 4],
    uv2: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct LightGpu {
    pos_flags: [f32; 4],
    rad_range: [f32; 4],
    p0: [f32; 4],
    p1: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct EmissiveGpu {
    p0_prob: [f32; 4],
    p1_alias: [f32; 4],
    p2_ds: [f32; 4],
    normal_pdf: [f32; 4],
    emissive_pad: [f32; 4],
}

/// One covered lightmap texel submitted to the GPU compute tracer.
#[derive(Clone, Copy, Debug)]
pub(crate) struct GpuTexel {
    pub page: u32,
    pub index: u32,
    pub position: Vec3,
    pub normal: Vec3,
    pub face: Vec3,
}

/// Raw accumulated lightmap buffers read back from the GPU.
pub(crate) struct GpuLightmapOut {
    pub sums: Vec<Vec3>,
    pub welfords: Vec<WelfordLuma>,
    pub along: Vec<(Vec3, f32)>,
    pub inside: Vec<u32>,
    pub done: u32,
}

struct GpuContext {
    device: wgpu::Device,
    queue: wgpu::Queue,
    max_storage_binding: u64,
}

impl GpuContext {
    fn acquire() -> Option<Self> {
        if std::env::var("OG_RENDERER").is_ok_and(|v| v.trim().eq_ignore_ascii_case("none")) {
            return None;
        }
        let descriptor = wgpu::InstanceDescriptor {
            backends: wgpu::Backends::PRIMARY,
            ..wgpu::InstanceDescriptor::new_without_display_handle()
        };
        #[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
        let descriptor = {
            let mut descriptor = descriptor;
            descriptor.backend_options.dx12.shader_compiler = wgpu::Dx12Compiler::StaticDxc;
            descriptor
        };
        let instance = wgpu::Instance::new(descriptor);
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            ..Default::default()
        }))
        .ok()?;
        let limits = adapter.limits();
        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            label: Some("og-bake-preview"),
            required_limits: wgpu::Limits {
                max_storage_buffer_binding_size: limits.max_storage_buffer_binding_size,
                max_buffer_size: limits.max_buffer_size,
                ..wgpu::Limits::default()
            },
            ..Default::default()
        }))
        .ok()?;
        let max_storage_binding = device.limits().max_storage_buffer_binding_size;
        Some(Self {
            device,
            queue,
            max_storage_binding,
        })
    }

    fn create_storage_init(
        &self,
        label: &str,
        bytes: &[u8],
        read_write: bool,
    ) -> Option<wgpu::Buffer> {
        let size = (bytes.len() as u64).max(16);
        if size > self.max_storage_binding {
            return None;
        }
        let mut usage = wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST;
        if read_write {
            usage |= wgpu::BufferUsages::COPY_SRC;
        }
        let buf = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some(label),
            size,
            usage,
            mapped_at_creation: false,
        });
        if !bytes.is_empty() {
            self.queue.write_buffer(&buf, 0, bytes);
        }
        Some(buf)
    }

    fn readback_vec4(&self, src: &wgpu::Buffer, count: usize) -> Option<Vec<[f32; 4]>> {
        let byte_size = (count * std::mem::size_of::<[f32; 4]>()) as u64;
        if byte_size == 0 {
            return Some(Vec::new());
        }
        let staging = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("og-bake-readback"),
            size: byte_size,
            usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let mut enc = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("og-bake-readback-enc"),
            });
        enc.copy_buffer_to_buffer(src, 0, &staging, 0, byte_size);
        self.queue.submit(Some(enc.finish()));

        let slice = staging.slice(..);
        let (tx, rx) = mpsc::channel();
        slice.map_async(wgpu::MapMode::Read, move |res| {
            let _ = tx.send(res);
        });
        loop {
            let _ = self.device.poll(wgpu::PollType::Poll);
            if let Ok(res) = rx.try_recv() {
                res.ok()?;
                break;
            }
            std::thread::yield_now();
        }
        let data = slice.get_mapped_range().ok()?;
        let out: Vec<[f32; 4]> = bytemuck::cast_slice(&data).to_vec();
        drop(data);
        staging.unmap();
        Some(out)
    }
}

struct PackedScene {
    nodes: Vec<BvhNodeGpu>,
    tris: Vec<TriGpu>,
    lights: Vec<LightGpu>,
    emissives: Vec<EmissiveGpu>,
    media: Vec<[f32; 4]>,
    num_nodes: u32,
    num_lights: u32,
    num_emissive: u32,
    sky_info: [u32; 4],
    sky_p0: [f32; 4],
    sky_p1: [f32; 4],
    sky_p2: [f32; 4],
}

fn pack_scene(scene: &Scene, tracer: &Tracer<'_>) -> PackedScene {
    let bvh = tracer.bvh();
    let raw_nodes = bvh.nodes();
    let order = bvh.order();
    let num_nodes = raw_nodes.len() as u32;
    let mut nodes: Vec<BvhNodeGpu> = raw_nodes
        .iter()
        .map(|n| BvhNodeGpu {
            min_first: [n.min.x, n.min.y, n.min.z, f32::from_bits(n.first)],
            max_count: [n.max.x, n.max.y, n.max.z, f32::from_bits(n.count)],
        })
        .collect();
    if nodes.is_empty() {
        nodes.push(BvhNodeGpu::zeroed());
    }

    // Reorder triangles into BVH leaf order so WGSL reads tris[first..first+count] directly.
    let raw_tris = tracer.triangles();
    let fallback_mat = crate::Material::default();
    let mut tris = Vec::with_capacity(order.len().max(1));
    for &orig_tri in order {
        let (mi, [a, b, c]) = raw_tris[orig_tri as usize];
        let m = &scene.meshes[mi as usize];
        let mat = scene
            .materials
            .get(m.material)
            .or_else(|| scene.materials.last())
            .unwrap_or(&fallback_mat);
        let p0 = m.positions[a as usize];
        let p1 = m.positions[b as usize];
        let p2 = m.positions[c as usize];
        let e1 = p1 - p0;
        let e2 = p2 - p0;
        let face = e1.cross(e2).normalize_or(Vec3::Y);
        let (n0, n1, n2) = if m.normals.len() == m.positions.len() {
            (
                m.normals[a as usize],
                m.normals[b as usize],
                m.normals[c as usize],
            )
        } else {
            (face, face, face)
        };
        let [uv0, uv1, uv2] = [a, b, c].map(|i| {
            let uv = |uvs: &[Vec2]| {
                if uvs.len() == m.positions.len() {
                    uvs[i as usize]
                } else {
                    Vec2::ZERO
                }
            };
            let base = uv(&m.uvs);
            let emission = uv(m.emissive_uvs());
            [base.x, base.y, emission.x, emission.y]
        });
        let avg_tint = if m.colors.len() == m.positions.len() {
            (m.colors[a as usize] + m.colors[b as usize] + m.colors[c as usize]) / 3.0
        } else {
            Vec3::ONE
        };
        let avg_op = if m.opacity.len() == m.positions.len() {
            (m.opacity[a as usize] + m.opacity[b as usize] + m.opacity[c as usize]) / 3.0
        } else {
            1.0
        };
        let base_img = mat
            .base_map
            .filter(|&i| i < scene.images.len())
            .map_or(INVALID_U32, |i| i as u32);
        let em_img = mat
            .emissive_map
            .filter(|&i| i < scene.images.len())
            .map_or(INVALID_U32, |i| i as u32);
        let albedo = mat.base_color * avg_tint * (1.0 - mat.metallic.clamp(0.0, 1.0));
        let pdf_area = tracer.emissive.pdf_area(orig_tri);
        let flags = u32::from(mat.double_sided);

        tris.push(TriGpu {
            p0_base_img: [p0.x, p0.y, p0.z, f32::from_bits(base_img)],
            e1_em_img: [e1.x, e1.y, e1.z, f32::from_bits(em_img)],
            e2_pdf: [e2.x, e2.y, e2.z, pdf_area],
            n0_flags: [n0.x, n0.y, n0.z, f32::from_bits(flags)],
            n1_alpha: [n1.x, n1.y, n1.z, mat.alpha_cutoff],
            n2_op: [n2.x, n2.y, n2.z, avg_op],
            albedo_pad: [albedo.x, albedo.y, albedo.z, 0.0],
            emissive_pad: [mat.emissive.x, mat.emissive.y, mat.emissive.z, 0.0],
            uv0,
            uv1,
            uv2,
        });
    }
    if tris.is_empty() {
        tris.push(TriGpu::zeroed());
    }

    // Lights (sun first, then point/spot/rect)
    let mut lights = Vec::new();
    if let Some(sun) = scene.sun {
        let dir = sun.direction_to_light.normalize_or(Vec3::Y);
        let rad = sun.color * sun.intensity;
        let flags = if sun.mobility == LightMobility::Static {
            8u32
        } else {
            0u32
        };
        lights.push(LightGpu {
            pos_flags: [dir.x, dir.y, dir.z, f32::from_bits(flags)],
            rad_range: [rad.x, rad.y, rad.z, 0.0],
            p0: [0.0; 4],
            p1: [0.0; 4],
        });
    }
    for l in &scene.lights {
        let rad = l.radiance();
        let is_static = if l.mobility == LightMobility::Static {
            8u32
        } else {
            0u32
        };
        match l.kind {
            LightKind::Point => {
                let flags = 1u32 | is_static;
                lights.push(LightGpu {
                    pos_flags: [
                        l.position.x,
                        l.position.y,
                        l.position.z,
                        f32::from_bits(flags),
                    ],
                    rad_range: [rad.x, rad.y, rad.z, l.range],
                    p0: [0.0, 0.0, 0.0, l.radius],
                    p1: [0.0; 4],
                });
            }
            LightKind::Spot {
                direction,
                angle_degrees,
                penumbra,
            } => {
                let flags = 2u32 | is_static;
                let axis = direction.normalize_or(Vec3::NEG_Y);
                let (cos_outer, cos_inner) = spot_cone(angle_degrees, penumbra);
                lights.push(LightGpu {
                    pos_flags: [
                        l.position.x,
                        l.position.y,
                        l.position.z,
                        f32::from_bits(flags),
                    ],
                    rad_range: [rad.x, rad.y, rad.z, l.range],
                    p0: [axis.x, axis.y, axis.z, cos_outer],
                    p1: [0.0, 0.0, l.radius, cos_inner],
                });
            }
            LightKind::Rect {
                half_width,
                half_height,
                two_sided,
            } => {
                let flags = 3u32 | is_static | if two_sided { 16u32 } else { 0u32 };
                let area = 4.0 * half_width.cross(half_height).length();
                lights.push(LightGpu {
                    pos_flags: [
                        l.position.x,
                        l.position.y,
                        l.position.z,
                        f32::from_bits(flags),
                    ],
                    rad_range: [rad.x, rad.y, rad.z, l.range],
                    p0: [half_width.x, half_width.y, half_width.z, area],
                    p1: [half_height.x, half_height.y, half_height.z, 0.0],
                });
            }
        }
    }
    let num_lights = lights.len() as u32;
    if lights.is_empty() {
        lights.push(LightGpu::zeroed());
    }

    // Emissive Walker alias table
    let entries = tracer.emissive.entries();
    let probs = tracer.emissive.prob();
    let aliases = tracer.emissive.alias();
    let num_emissive = entries.len() as u32;
    let mut emissives = Vec::with_capacity(entries.len().max(1));
    for (i, e) in entries.iter().enumerate() {
        emissives.push(EmissiveGpu {
            p0_prob: [
                e.positions[0].x,
                e.positions[0].y,
                e.positions[0].z,
                probs[i],
            ],
            p1_alias: [
                e.positions[1].x,
                e.positions[1].y,
                e.positions[1].z,
                f32::from_bits(aliases[i]),
            ],
            p2_ds: [
                e.positions[2].x,
                e.positions[2].y,
                e.positions[2].z,
                f32::from_bits(u32::from(e.double_sided)),
            ],
            normal_pdf: [e.normal.x, e.normal.y, e.normal.z, e.pdf_select / e.area],
            emissive_pad: [e.emissive.x, e.emissive.y, e.emissive.z, 0.0],
        });
    }
    if emissives.is_empty() {
        emissives.push(EmissiveGpu::zeroed());
    }

    // Media buffer: [image_metas...] [image_texels...] [env_pixels...]
    let num_images = scene.images.len();
    let total_img_texels: usize = scene.images.iter().map(|im| im.texels.len()).sum();
    let env_len = match &scene.sky {
        SkyModel::Equirect(env) => env.pixels().len(),
        _ => 0,
    };
    let mut media = Vec::with_capacity((num_images + total_img_texels + env_len).max(1));
    let mut cursor = num_images as u32;
    for im in &scene.images {
        media.push([
            f32::from_bits(cursor),
            f32::from_bits(im.width),
            f32::from_bits(im.height),
            0.0,
        ]);
        cursor += im.texels.len() as u32;
    }
    for im in &scene.images {
        media.extend_from_slice(&im.texels);
    }
    let env_offset = media.len() as u32;
    let (sky_info, sky_p0, sky_p1, sky_p2) = match &scene.sky {
        SkyModel::Constant(c) => (
            [0, 0, 0, env_offset],
            [c.x, c.y, c.z, 0.0],
            [0.0; 4],
            [0.0; 4],
        ),
        SkyModel::Nishita {
            sun_dir,
            sun_radiance,
            turbidity,
            rayleigh_scale,
            mie_scale,
            ground_albedo,
        } => (
            [1, 0, 0, env_offset],
            [sun_dir.x, sun_dir.y, sun_dir.z, *turbidity],
            [
                sun_radiance.x,
                sun_radiance.y,
                sun_radiance.z,
                *rayleigh_scale,
            ],
            [
                ground_albedo.x,
                ground_albedo.y,
                ground_albedo.z,
                *mie_scale,
            ],
        ),
        SkyModel::Equirect(env) => {
            for p in env.pixels() {
                media.push([p.x, p.y, p.z, 1.0]);
            }
            (
                [2, env.width(), env.height(), env_offset],
                [0.0; 4],
                [0.0; 4],
                [0.0; 4],
            )
        }
    };
    if media.is_empty() {
        media.push([0.0; 4]);
    }

    PackedScene {
        nodes,
        tris,
        lights,
        emissives,
        media,
        num_nodes,
        num_lights,
        num_emissive,
        sky_info,
        sky_p0,
        sky_p1,
        sky_p2,
    }
}

type PackedSceneMeta = (u32, u32, u32, [u32; 4], [f32; 4], [f32; 4], [f32; 4]);

struct GpuPipeline {
    ctx: GpuContext,
    params_buf: wgpu::Buffer,
    params_stride: u32,
    scene_bg: wgpu::BindGroup,
    work_bgl: wgpu::BindGroupLayout,
    pipeline: wgpu::ComputePipeline,
    packed_meta: PackedSceneMeta,
}

impl GpuPipeline {
    fn build(
        scene: &Scene,
        tracer: &Tracer<'_>,
        entry_point: &str,
        num_chunks: usize,
    ) -> Option<Self> {
        let ctx = GpuContext::acquire()?;
        let packed = pack_scene(scene, tracer);
        let align = ctx
            .device
            .limits()
            .min_uniform_buffer_offset_alignment
            .max(256) as usize;
        let params_size = std::mem::size_of::<TraceParamsGpu>();
        let params_stride = params_size.div_ceil(align) * align;
        let params_buf = ctx.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("og-bake-params"),
            size: (params_stride * num_chunks.max(1)) as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let nodes_buf =
            ctx.create_storage_init("og-bake-nodes", bytemuck::cast_slice(&packed.nodes), false)?;
        let tris_buf =
            ctx.create_storage_init("og-bake-tris", bytemuck::cast_slice(&packed.tris), false)?;
        let lights_buf = ctx.create_storage_init(
            "og-bake-lights",
            bytemuck::cast_slice(&packed.lights),
            false,
        )?;
        let emissives_buf = ctx.create_storage_init(
            "og-bake-emissives",
            bytemuck::cast_slice(&packed.emissives),
            false,
        )?;
        let media_buf =
            ctx.create_storage_init("og-bake-media", bytemuck::cast_slice(&packed.media), false)?;

        let ro_entry = |binding: u32| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::COMPUTE,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Storage { read_only: true },
                has_dynamic_offset: false,
                min_binding_size: None,
            },
            count: None,
        };
        let scene_bgl = ctx
            .device
            .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("og-bake-scene-bgl"),
                entries: &[
                    wgpu::BindGroupLayoutEntry {
                        binding: 0,
                        visibility: wgpu::ShaderStages::COMPUTE,
                        ty: wgpu::BindingType::Buffer {
                            ty: wgpu::BufferBindingType::Uniform,
                            has_dynamic_offset: true,
                            min_binding_size: std::num::NonZeroU64::new(params_size as u64),
                        },
                        count: None,
                    },
                    ro_entry(1),
                    ro_entry(2),
                    ro_entry(3),
                    ro_entry(4),
                    ro_entry(5),
                ],
            });
        let work_bgl = ctx
            .device
            .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("og-bake-work-bgl"),
                entries: &[
                    ro_entry(0),
                    wgpu::BindGroupLayoutEntry {
                        binding: 1,
                        visibility: wgpu::ShaderStages::COMPUTE,
                        ty: wgpu::BindingType::Buffer {
                            ty: wgpu::BufferBindingType::Storage { read_only: false },
                            has_dynamic_offset: false,
                            min_binding_size: None,
                        },
                        count: None,
                    },
                ],
            });

        let scene_bg = ctx.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("og-bake-scene-bg"),
            layout: &scene_bgl,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                        buffer: &params_buf,
                        offset: 0,
                        size: std::num::NonZeroU64::new(params_size as u64),
                    }),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: nodes_buf.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: tris_buf.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: lights_buf.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 4,
                    resource: emissives_buf.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 5,
                    resource: media_buf.as_entire_binding(),
                },
            ],
        });

        let scope = ctx.device.push_error_scope(wgpu::ErrorFilter::Validation);
        let shader = ctx
            .device
            .create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some("og-bake-trace-wgsl"),
                source: wgpu::ShaderSource::Wgsl(SHADER_SOURCE.into()),
            });
        let layout = ctx
            .device
            .create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("og-bake-layout"),
                bind_group_layouts: &[Some(&scene_bgl), Some(&work_bgl)],
                immediate_size: 0,
            });
        let pipeline = ctx
            .device
            .create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                label: Some("og-bake-pipeline"),
                layout: Some(&layout),
                module: &shader,
                entry_point: Some(entry_point),
                compilation_options: Default::default(),
                cache: None,
            });
        if let Some(err) = pollster::block_on(scope.pop()) {
            let info = pollster::block_on(shader.get_compilation_info());
            for msg in &info.messages {
                eprintln!("[og-bake gpu] wgsl {:?}: {}", msg.message_type, msg.message);
            }
            eprintln!("[og-bake gpu] pipeline validation error (falling back to CPU): {err}");
            return None;
        }

        Some(Self {
            ctx,
            params_buf,
            params_stride: params_stride as u32,
            scene_bg,
            work_bgl,
            pipeline,
            packed_meta: (
                packed.num_nodes,
                packed.num_lights,
                packed.num_emissive,
                packed.sky_info,
                packed.sky_p0,
                packed.sky_p1,
                packed.sky_p2,
            ),
        })
    }
}

/// Runs progressive GPU compute path tracing for `texels`, respecting
/// `max_seconds` and invoking `progress` after each pass.
#[allow(clippy::too_many_arguments)]
pub(crate) fn bake_lightmap(
    scene: &Scene,
    tracer: &Tracer<'_>,
    texels: &[GpuTexel],
    total: u32,
    pass_size: u32,
    bounces: u32,
    base_seed: u64,
    max_seconds: Option<f32>,
    started: Instant,
    progress: &mut dyn FnMut(u32, u32, f32),
) -> Option<GpuLightmapOut> {
    let n = texels.len();
    if n == 0 {
        return Some(GpuLightmapOut {
            sums: Vec::new(),
            welfords: Vec::new(),
            along: Vec::new(),
            inside: Vec::new(),
            done: total,
        });
    }
    let num_chunks = n.div_ceil(DISPATCH_CHUNK).max(1);
    let pipe = GpuPipeline::build(scene, tracer, "trace_lightmap", num_chunks)?;

    let mut work_in = Vec::with_capacity(n * 3);
    for t in texels {
        work_in.push([
            t.position.x,
            t.position.y,
            t.position.z,
            f32::from_bits(t.page),
        ]);
        work_in.push([t.normal.x, t.normal.y, t.normal.z, f32::from_bits(t.index)]);
        work_in.push([t.face.x, t.face.y, t.face.z, 0.0]);
    }
    let work_out_zero = vec![[0.0f32; 4]; n * 3];

    let in_buf =
        pipe.ctx
            .create_storage_init("og-bake-lm-in", bytemuck::cast_slice(&work_in), false)?;
    let out_buf = pipe.ctx.create_storage_init(
        "og-bake-lm-out",
        bytemuck::cast_slice(&work_out_zero),
        true,
    )?;
    let work_bg = pipe
        .ctx
        .device
        .create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("og-bake-lm-work-bg"),
            layout: &pipe.work_bgl,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: in_buf.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: out_buf.as_entire_binding(),
                },
            ],
        });

    let flags = u32::from(tracer.has_static()) | (u32::from(tracer.has_alpha_cutout()) << 1);
    let seed_lo = (base_seed & 0xFFFF_FFFF) as u32;
    let seed_hi = (base_seed >> 32) as u32;
    let (num_nodes, num_lights, num_emissive, sky_info, sky_p0, sky_p1, sky_p2) = pipe.packed_meta;

    let pass = pass_size.clamp(1, total);
    let stride = pipe.params_stride as usize;
    let mut staged = vec![0u8; num_chunks * stride];
    let mut done = 0u32;
    while done < total {
        let count = pass.min(total - done);
        for c in 0..num_chunks {
            let base = c * DISPATCH_CHUNK;
            let chunk = DISPATCH_CHUNK.min(n - base);
            let params = TraceParamsGpu {
                counts0: [num_nodes, num_lights, num_emissive, bounces],
                counts1: [base as u32, chunk as u32, done, count],
                counts2: [total, seed_lo, seed_hi, flags],
                misc: [tracer.epsilon, 0.0, 0.0, 0.0],
                sky_info,
                sky_p0,
                sky_p1,
                sky_p2,
            };
            let bytes = bytemuck::bytes_of(&params);
            staged[c * stride..c * stride + bytes.len()].copy_from_slice(bytes);
        }
        pipe.ctx.queue.write_buffer(&pipe.params_buf, 0, &staged);
        let mut enc = pipe
            .ctx
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("og-bake-lm-pass"),
            });
        {
            let mut cpass = enc.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("og-bake-lm-compute"),
                timestamp_writes: None,
            });
            cpass.set_pipeline(&pipe.pipeline);
            cpass.set_bind_group(1, &work_bg, &[]);
            for c in 0..num_chunks {
                let base = c * DISPATCH_CHUNK;
                let chunk = DISPATCH_CHUNK.min(n - base);
                cpass.set_bind_group(0, &pipe.scene_bg, &[c as u32 * pipe.params_stride]);
                let groups = (chunk as u32).div_ceil(WORKGROUP_SIZE);
                cpass.dispatch_workgroups(groups, 1, 1);
            }
        }
        pipe.ctx.queue.submit(Some(enc.finish()));
        let _ = pipe.ctx.device.poll(wgpu::PollType::wait_indefinitely());
        done += count;
        let secs = started.elapsed().as_secs_f32();
        progress(done, total, secs);
        if let Some(limit) = max_seconds
            && secs >= limit
        {
            break;
        }
    }

    let raw = pipe.ctx.readback_vec4(&out_buf, n * 3)?;
    let mut sums = Vec::with_capacity(n);
    let mut welfords = Vec::with_capacity(n);
    let mut along = Vec::with_capacity(n);
    let mut inside = Vec::with_capacity(n);
    for i in 0..n {
        let r = raw[i * 3];
        let d = raw[i * 3 + 1];
        let w = raw[i * 3 + 2];
        sums.push(Vec3::new(r[0], r[1], r[2]));
        inside.push(r[3].to_bits());
        along.push((Vec3::new(d[0], d[1], d[2]), d[3]));
        welfords.push(WelfordLuma {
            mean: w[0],
            m2: w[1],
            count: w[2].to_bits(),
        });
    }
    Some(GpuLightmapOut {
        sums,
        welfords,
        along,
        inside,
        done,
    })
}

/// Runs GPU compute path tracing for an SH probe grid (`positions`).
pub(crate) fn bake_volume(
    scene: &Scene,
    tracer: &Tracer<'_>,
    positions: &[Vec3],
    samples: u32,
    bounces: u32,
    base_seed: u64,
) -> Option<Vec<([Vec3; 4], bool)>> {
    let n = positions.len();
    if n == 0 {
        return Some(Vec::new());
    }
    let num_chunks = n.div_ceil(DISPATCH_CHUNK).max(1);
    let pipe = GpuPipeline::build(scene, tracer, "trace_volume", num_chunks)?;

    let work_in: Vec<[f32; 4]> = positions.iter().map(|p| [p.x, p.y, p.z, 0.0]).collect();
    let work_out_zero = vec![[0.0f32; 4]; n * 4];
    let in_buf =
        pipe.ctx
            .create_storage_init("og-bake-vol-in", bytemuck::cast_slice(&work_in), false)?;
    let out_buf = pipe.ctx.create_storage_init(
        "og-bake-vol-out",
        bytemuck::cast_slice(&work_out_zero),
        true,
    )?;
    let work_bg = pipe
        .ctx
        .device
        .create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("og-bake-vol-work-bg"),
            layout: &pipe.work_bgl,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: in_buf.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: out_buf.as_entire_binding(),
                },
            ],
        });

    let flags = u32::from(tracer.has_static()) | (u32::from(tracer.has_alpha_cutout()) << 1);
    let seed_lo = (base_seed & 0xFFFF_FFFF) as u32;
    let seed_hi = (base_seed >> 32) as u32;
    let (num_nodes, num_lights, num_emissive, sky_info, sky_p0, sky_p1, sky_p2) = pipe.packed_meta;

    let pass = 32u32.clamp(1, samples);
    let stride = pipe.params_stride as usize;
    let mut staged = vec![0u8; num_chunks * stride];
    let mut done = 0u32;
    while done < samples {
        let count = pass.min(samples - done);
        for c in 0..num_chunks {
            let base = c * DISPATCH_CHUNK;
            let chunk = DISPATCH_CHUNK.min(n - base);
            let params = TraceParamsGpu {
                counts0: [num_nodes, num_lights, num_emissive, bounces],
                counts1: [base as u32, chunk as u32, done, count],
                counts2: [samples, seed_lo, seed_hi, flags],
                misc: [tracer.epsilon, 0.0, 0.0, 0.0],
                sky_info,
                sky_p0,
                sky_p1,
                sky_p2,
            };
            let bytes = bytemuck::bytes_of(&params);
            staged[c * stride..c * stride + bytes.len()].copy_from_slice(bytes);
        }
        pipe.ctx.queue.write_buffer(&pipe.params_buf, 0, &staged);
        let mut enc = pipe
            .ctx
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("og-bake-vol-pass"),
            });
        {
            let mut cpass = enc.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("og-bake-vol-compute"),
                timestamp_writes: None,
            });
            cpass.set_pipeline(&pipe.pipeline);
            cpass.set_bind_group(1, &work_bg, &[]);
            for c in 0..num_chunks {
                let base = c * DISPATCH_CHUNK;
                let chunk = DISPATCH_CHUNK.min(n - base);
                cpass.set_bind_group(0, &pipe.scene_bg, &[c as u32 * pipe.params_stride]);
                let groups = (chunk as u32).div_ceil(WORKGROUP_SIZE);
                cpass.dispatch_workgroups(groups, 1, 1);
            }
        }
        pipe.ctx.queue.submit(Some(enc.finish()));
        let _ = pipe.ctx.device.poll(wgpu::PollType::wait_indefinitely());
        done += count;
    }

    let raw = pipe.ctx.readback_vec4(&out_buf, n * 4)?;
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let s0 = raw[i * 4];
        let s1 = raw[i * 4 + 1];
        let s2 = raw[i * 4 + 2];
        let s3 = raw[i * 4 + 3];
        let back = s0[3].to_bits();
        let sh = [
            Vec3::new(s0[0], s0[1], s0[2]),
            Vec3::new(s1[0], s1[1], s1[2]),
            Vec3::new(s2[0], s2[1], s2[2]),
            Vec3::new(s3[0], s3[1], s3[2]),
        ];
        out.push((sh, back * 10 > samples * 3));
    }
    Some(out)
}
