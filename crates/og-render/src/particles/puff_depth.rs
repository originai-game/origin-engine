//! What the sun's light has crossed of the puffs (smoke, dust, steam,
//! spray): the frame's medium billboards drawn from the sun into a map of
//! their optical depth, which the puffs, the surfaces under them and the
//! volumetric fog take off the sun (frame.wgsl `puff_shadow`).
//!
//! A deep opacity map (Yuksel and Keyser 2008): one draw finds the depths
//! the puffs over each texel begin and end at, a second adds each puff's
//! optical depth to the [`PLANES`] planes between them that lie past it,
//! each puff the ball it stands for. Both add or take a maximum, so nothing
//! is sorted. A medium that scatters forwards takes less from the beam: the
//! peak of its phase (g²) stays in it (delta-Eddington, Joseph 1976).
//!
//! The planes lie in the layers of the clouds' shadow map past the clouds'
//! own (puff_pack.wgsl), so no pipeline gives up a texture for them; the
//! clouds' layers are neither written nor baked again for them. The map
//! covers the box of the systems that cast, wherever the camera looks, or
//! the [`REACH`] round the eye where that is wider, in whole texels of the
//! world: it does not move with the camera.

use super::particles_gpu::ParticleViewGpu;
use crate::deferred::Deferred;
use crate::frame::Frustum;
use glam::{Vec3, Vec4Swizzles};

/// The map's side in texels (frame.wgsl PUFF_SIDE).
pub(crate) const SIDE: u32 = 256;
/// Planes a texel holds the optical depth at (frame.wgsl PUFF_PLANES).
const PLANES: usize = 8;
const _: () = assert!(PLANES == 2 * 4, "two rgba targets");
/// The layers of the clouds' shadow map the planes and their span take, a
/// quarter of a layer for each pair of values.
pub(crate) const LAYERS: u32 = 2;
/// How far round the eye the map reaches at most (m).
const REACH: f32 = 64.0;

const SPAN: wgpu::TextureFormat = wgpu::TextureFormat::Rg16Float;
const DEPTHS: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;
pub(crate) const PACK_WGSL: &str = wgsl!("puff_pack.wgsl");

/// Whether `scene` can have puffs: its frames hold a map then, from the
/// first.
pub(crate) fn wanted(scene: &crate::RenderScene) -> bool {
    !scene.effects.particles.is_empty()
        || scene
            .world
            .water
            .iter()
            .any(|b| matches!(&b.form, crate::WaterForm::River(r) if !r.course.falls().is_empty()))
}

/// Where a frame's map lies.
pub(crate) struct Fit {
    /// The frame uniform's rows (frame.wgsl `puffs`): a point's place on the
    /// map and its share of the box's depth, then 1.
    pub rows: [[f32; 4]; 4],
    /// The sun as the particles' camera.
    view: ParticleViewGpu,
    pub frustum: Frustum,
}

/// The map over `boxes` (each a casting system's bound) for the light
/// towards `to_light`, seen from `eye` in a frame whose zero is `origin`.
pub(crate) fn fit(
    boxes: impl Iterator<Item = (Vec3, Vec3)>,
    to_light: Vec3,
    eye: Vec3,
    origin: Vec3,
) -> Option<Fit> {
    let up = if to_light.y.abs() > 0.99 {
        Vec3::Z
    } else {
        Vec3::Y
    };
    let turn = glam::camera::rh::view::look_to_mat4(Vec3::ZERO, -to_light, up);
    let (mut lo, mut hi) = (Vec3::INFINITY, Vec3::NEG_INFINITY);
    for (a, b) in boxes {
        if eye.clamp(a, b).distance(eye) > 2.0 * REACH {
            continue;
        }
        for k in 0..8 {
            let at = |bit: u32| if k & bit == 0 { 0.0 } else { 1.0 };
            let corner = a + (b - a) * Vec3::new(at(1), at(2), at(4));
            let p = turn.transform_point3(corner);
            lo = lo.min(p);
            hi = hi.max(p);
        }
    }
    if !(lo.is_finite() && hi.is_finite()) {
        return None;
    }
    // Two texels of margin on each side, in quarters of an octave.
    let wide = (hi - lo).truncate().max_element().max(1.0) * SIDE as f32 / (SIDE - 4) as f32;
    let wide = 2f32.powf((wide.log2() * 4.0).ceil() / 4.0);
    let (side, middle) = if wide <= 2.0 * REACH {
        (wide, 0.5 * (lo + hi))
    } else {
        (2.0 * REACH, turn.transform_point3(eye))
    };
    let middle = crate::shadow_fit::snap_cell(middle, side / SIDE as f32, turn, origin);
    let (near, deep) = (-hi.z, (hi.z - lo.z).max(1.0));
    let (right, upward) = (turn.row(0).xyz(), turn.row(1).xyz());
    let from = turn
        .transpose()
        .transform_vector3(Vec3::new(middle.x, middle.y, -near));
    let half = 0.5 * side;
    let view_proj =
        glam::camera::rh::proj::directx::orthographic(-half, half, -half, half, 0.0, deep)
            * glam::camera::rh::view::look_to_mat4(from, -to_light, up);
    let texels = SIDE as f32;
    let row = |axis: Vec3, at: f32| axis.extend(at).to_array();
    Some(Fit {
        rows: [
            row(right / side, 0.5 - middle.x / side),
            row(-upward / side, 0.5 + middle.y / side),
            row(-to_light / deep, -near / deep),
            [1.0, 0.0, 0.0, 0.0],
        ],
        view: ParticleViewGpu {
            view_proj: view_proj.to_cols_array_2d(),
            cam_pos: from.extend(1.0).to_array(),
            cam_forward: (-to_light).extend(deep).to_array(),
            cam_right: right.extend(0.0).to_array(),
            cam_up: upward.extend(0.0).to_array(),
            screen: [texels, texels, 1.0 / texels, 1.0 / texels],
        },
        frustum: Frustum::from_view_proj(view_proj),
    })
}

/// The targets the puffs are drawn from the sun into, made with the first
/// puff that casts.
pub(crate) struct PuffDepth {
    pub span: wgpu::TextureView,
    pub planes: [wgpu::TextureView; 2],
    pub view: wgpu::Buffer,
    pack: Deferred<wgpu::ComputePipeline>,
    group: wgpu::BindGroup,
}

impl PuffDepth {
    /// `map`: the clouds' shadow map with the puffs' layers.
    pub(crate) fn new(device: &wgpu::Device, map: &wgpu::TextureView) -> PuffDepth {
        let target = |format| {
            device
                .create_texture(&wgpu::TextureDescriptor {
                    label: Some("puff depth"),
                    size: wgpu::Extent3d {
                        width: SIDE,
                        height: SIDE,
                        depth_or_array_layers: 1,
                    },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format,
                    usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                        | wgpu::TextureUsages::TEXTURE_BINDING,
                    view_formats: &[],
                    texture_binding_view_dimension: None,
                })
                .create_view(&Default::default())
        };
        let (span, planes) = (target(SPAN), [target(DEPTHS), target(DEPTHS)]);
        let read = |binding| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::COMPUTE,
            ty: wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Float { filterable: false },
                view_dimension: wgpu::TextureViewDimension::D2,
                multisampled: false,
            },
            count: None,
        };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("puff pack"),
            entries: &[
                read(0),
                read(1),
                read(2),
                wgpu::BindGroupLayoutEntry {
                    binding: 3,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::StorageTexture {
                        access: wgpu::StorageTextureAccess::WriteOnly,
                        format: wgpu::TextureFormat::R32Float,
                        view_dimension: wgpu::TextureViewDimension::D2Array,
                    },
                    count: None,
                },
            ],
        });
        let entry = |binding, view| wgpu::BindGroupEntry {
            binding,
            resource: wgpu::BindingResource::TextureView(view),
        };
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("puff pack"),
            layout: &layout,
            entries: &[
                entry(0, &span),
                entry(1, &planes[0]),
                entry(2, &planes[1]),
                entry(3, map),
            ],
        });
        let pack = {
            let device = device.clone();
            Deferred::anywhere(move || {
                let module = crate::gpu::shader_module(
                    &device,
                    wgpu::ShaderModuleDescriptor {
                        label: Some("puff pack"),
                        source: wgpu::ShaderSource::Wgsl(PACK_WGSL.into()),
                    },
                );
                let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                    label: Some("puff pack"),
                    bind_group_layouts: &[Some(&layout)],
                    immediate_size: 0,
                });
                crate::traffic::create_compute_pipeline(
                    &device,
                    &wgpu::ComputePipelineDescriptor {
                        label: Some("puff pack"),
                        layout: Some(&layout),
                        module: &module,
                        entry_point: Some("main"),
                        compilation_options: Default::default(),
                        cache: crate::pipeline_cache::of(&device).as_ref(),
                    },
                )
            })
        };
        crate::deferred::Start::start(&pack);
        let view = crate::traffic::create_buffer(
            device,
            &wgpu::BufferDescriptor {
                label: Some("puff depth view"),
                size: std::mem::size_of::<ParticleViewGpu>() as u64,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            },
        );
        PuffDepth {
            span,
            planes,
            view,
            pack,
            group,
        }
    }

    pub(crate) fn write(&self, queue: &wgpu::Queue, fit: &Fit) {
        crate::traffic::write_buffer(queue, &self.view, 0, bytemuck::bytes_of(&fit.view));
    }

    /// Whether the map can be filled this frame.
    pub(crate) fn ready(&self) -> bool {
        self.pack.ready().is_some()
    }

    /// Packs the drawn targets into the map.
    pub(crate) fn pack(&self, encoder: &mut crate::Encoder) {
        let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("puff pack"),
            timestamp_writes: None,
        });
        pass.set_pipeline(self.pack.wait());
        pass.set_bind_group(0, &self.group, &[]);
        pass.dispatch_workgroups(SIDE / 8, SIDE / 8, 1);
    }
}

/// The draw's targets: the span's (`planes` false), each texel's farthest of
/// both ends, or the planes', each the sum of what lies before it.
pub(crate) fn draw_targets(planes: bool) -> Vec<Option<wgpu::ColorTargetState>> {
    let blend = |operation| {
        let part = wgpu::BlendComponent {
            src_factor: wgpu::BlendFactor::One,
            dst_factor: wgpu::BlendFactor::One,
            operation,
        };
        Some(wgpu::BlendState {
            color: part,
            alpha: part,
        })
    };
    let target = |format, blend| {
        Some(wgpu::ColorTargetState {
            format,
            blend,
            write_mask: wgpu::ColorWrites::ALL,
        })
    };
    if planes {
        vec![target(DEPTHS, blend(wgpu::BlendOperation::Add)); 2]
    } else {
        vec![target(SPAN, blend(wgpu::BlendOperation::Max))]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::{Mat4, Vec4};

    fn on_map(fit: &Fit, p: Vec3) -> Vec3 {
        let at = |k: usize| Vec4::from_array(fit.rows[k]).dot(p.extend(1.0));
        Vec3::new(at(0), at(1), at(2))
    }

    #[test]
    fn the_map_holds_still_in_the_world_while_the_eye_moves() {
        let sun = Vec3::new(0.7, 0.3, -0.5).normalize();
        let small = [(Vec3::new(3.0, 0.0, -9.0), Vec3::new(15.0, 7.0, 4.0))];
        let wide = [(Vec3::new(-300.0, 0.0, -300.0), Vec3::splat(300.0))];
        let point = Vec3::new(8.3, 1.2, -2.6);
        for boxes in [small, wide] {
            let first = fit(boxes.into_iter(), sun, Vec3::ZERO, Vec3::ZERO).expect("it casts");
            for step in 1..40 {
                let eye = Vec3::new(0.137, 0.02, 0.291) * step as f32;
                let moved = fit(boxes.into_iter(), sun, eye, Vec3::ZERO).expect("it casts");
                let texels =
                    (on_map(&moved, point) - on_map(&first, point)).truncate() * SIDE as f32;
                assert!(
                    (texels - texels.round()).abs().max_element() < 0.01,
                    "{texels}"
                );
            }
        }
    }

    #[test]
    fn the_draw_and_the_read_agree_and_hold_every_box() {
        for sun in [
            Vec3::new(0.7, 0.3, -0.5),
            Vec3::new(-0.2, 0.9, 0.1),
            Vec3::Y,
        ] {
            let sun = sun.normalize();
            let (a, b) = (Vec3::new(3.0, 0.0, -9.0), Vec3::new(15.0, 7.0, 4.0));
            let map = fit([(a, b)].into_iter(), sun, Vec3::ZERO, Vec3::ZERO).expect("it casts");
            for p in [a, b, Vec3::new(a.x, b.y, a.z), Vec3::new(b.x, a.y, a.z)] {
                let read = on_map(&map, p);
                assert!(
                    read.cmpge(Vec3::splat(-1e-4)).all() && read.cmple(Vec3::splat(1.0001)).all()
                );
                let clip = Mat4::from_cols_array_2d(&map.view.view_proj).project_point3(p);
                let drawn = Vec3::new(0.5 + 0.5 * clip.x, 0.5 - 0.5 * clip.y, clip.z);
                assert!((read - drawn).abs().max_element() < 1e-4, "{read} {drawn}");
            }
            // Nearer the sun is nearer the map's front.
            assert!(on_map(&map, a + sun).z < on_map(&map, a).z);
        }
    }
}
