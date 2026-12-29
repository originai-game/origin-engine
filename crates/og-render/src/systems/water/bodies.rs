//! A body's own uniform and views this frame ([`Prepared`]): its block
//! (uniform.rs `body_gpu`), its form's maps (a seabed, a river's flow, the
//! disturbance's square, og.WaterSurface's heights, uploaded into its
//! [`Slot`]) and its geometry, which its own and the reflection probes'
//! groups bind.

use super::body::{LakeOutline, WaterBody, WaterForm, WaterHeights};
use super::draw::Shape;
use super::prepare::WaterRenderer;
use super::uniform::{BodyLook, FormGpu, MAP_NONE, MAP_RIVER, MAP_SHORE, WaterGpu, body_gpu};
use super::waves::BodyWaves;
use std::sync::Arc;

/// Key for caching a water body's bind group across frames.
pub(super) type WaterBindKey = (
    wgpu::TextureView,
    wgpu::TextureView,
    wgpu::TextureView,
    wgpu::TextureView,
    Option<wgpu::TextureView>,
    Option<wgpu::TextureView>,
    Option<wgpu::TextureView>,
    Option<wgpu::TextureView>,
    Option<wgpu::TextureView>,
    Option<wgpu::TextureView>,
);

/// A body's slot: its uniform buffer, og.WaterSurface's heights, and cached bind group.
pub(super) struct Slot {
    pub uniform: wgpu::Buffer,
    pub heights: Option<(u32, wgpu::Texture, wgpu::TextureView)>,
    pub bind_cache: crate::gpu::bind_cache::SingleBindCache<WaterBindKey>,
}

/// A body's uniform and views this frame, for its own and the probe
/// faces' groups.
pub(super) struct Prepared {
    pub gpu: WaterGpu,
    pub shape: Option<Shape>,
    pub waves: wgpu::TextureView,
    pub form_map: Option<wgpu::TextureView>,
    pub stir: Option<wgpu::TextureView>,
    pub clip_grid: Option<wgpu::TextureView>,
}

impl WaterRenderer {
    /// Body `i`'s uniform and views this frame.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn prepare_body(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        i: usize,
        body: &WaterBody,
        waves: BodyWaves,
        look: &BodyLook,
        (planar, traced, lens, within): (bool, bool, [f32; 4], bool),
        foam: super::foam::FoamGpu,
        mesh_buffers: &dyn Fn(
            crate::MeshHandle,
        ) -> Option<(wgpu::Buffer, wgpu::Buffer, u32, u32, i32)>,
    ) -> Prepared {
        let heights = upload_heights(
            device,
            queue,
            &mut self.slots[i].heights,
            body.heights.as_ref(),
        );
        let stir = self.stir.iter().find(|s| s.covers(i, body));
        let mut form = FormGpu {
            heights: heights.map_or([0.0; 4], |h| [h.size, h.resolution as f32, 1.0, 0.0]),
            stir: match stir {
                Some(s) => [s.centre.x, s.centre.y, 1.0 / s.side.max(1e-3), 1.0],
                _ => [0.0; 4],
            },
            map: [0.0, 0.0, 0.0, MAP_NONE],
            falls: look.falls,
            ..Default::default()
        };
        let mut form_map = None;
        let shape = match &body.form {
            WaterForm::Sea(s) => {
                if let Some(shore) = &s.shore {
                    form.map = shore_map(shore);
                    form.map_size = [
                        shore.field.columns as f32,
                        shore.field.rows as f32,
                        0.0,
                        0.0,
                    ];
                    form_map = shore_view(&self.shores, body).cloned();
                }
                clip_shape(&waves)
            }
            WaterForm::Lake(l) => match &l.outline {
                LakeOutline::Rect(_) => clip_shape(&waves),
                LakeOutline::Mesh { mesh, .. } => {
                    mesh_buffers(*mesh).map(|(v, idx, first_index, n, base)| Shape::Mesh {
                        vertices: v,
                        indices: idx,
                        first_index,
                        count: n,
                        base,
                    })
                }
            },
            WaterForm::River(r) => self.rivers.iter().find(|m| m.fits(&r.course)).map(|m| {
                form.map = [0.0, 0.0, 0.0, MAP_RIVER];
                form.map_size = [m.flow_size[0] as f32, m.flow_size[1] as f32, 0.0, 0.0];
                form_map = Some(m.flow.clone());
                Shape::Mesh {
                    vertices: m.vertices.clone(),
                    indices: m.indices.clone(),
                    first_index: 0,
                    count: m.count,
                    base: 0,
                }
            }),
        };
        let gpu = WaterGpu {
            body: body_gpu(body, &waves.gpu, look, planar, traced, lens, within),
            waves: waves.gpu,
            foam,
            form,
        };
        Prepared {
            gpu,
            shape,
            waves: waves.field,
            form_map,
            stir: stir.map(|s| s.view.clone()),
            clip_grid: waves.clip.map(|c| c.grid),
        }
    }
}

/// A clipmap body's geometry this frame (none where no level reaches it).
fn clip_shape(waves: &BodyWaves) -> Option<Shape> {
    let c = waves.clip.as_ref()?;
    (!c.ranges.is_empty()).then(|| Shape::Clip {
        indices: c.indices.clone(),
        ranges: c.ranges.clone(),
    })
}

/// The form map's block of a seabed (`FormGpu::map`): its sample (0, 0)
/// in the frame's xz, its cell, [`MAP_SHORE`].
pub(super) fn shore_map(shore: &super::body::WaterShore) -> [f32; 4] {
    [shore.origin.x, shore.origin.y, shore.field.cell, MAP_SHORE]
}

/// The texture of `body`'s seabed among `shores`, if it has one.
pub(super) fn shore_view<'a>(
    shores: &'a [(Arc<og_env::ocean::Shore>, wgpu::TextureView)],
    body: &WaterBody,
) -> Option<&'a wgpu::TextureView> {
    let s = super::shore::sea_shore(body)?;
    shores
        .iter()
        .find(|(f, _)| Arc::ptr_eq(f, &s.field))
        .map(|(_, v)| v)
}

/// og.WaterSurface's heights the renderer draws (2 to 512 a side, all of
/// them, over a positive size), uploaded into `slot` (r32float), or none.
fn upload_heights<'a>(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    slot: &mut Option<(u32, wgpu::Texture, wgpu::TextureView)>,
    heights: Option<&'a WaterHeights>,
) -> Option<&'a WaterHeights> {
    let Some(f) = heights.filter(|f| {
        (2..=512).contains(&f.resolution)
            && f.heights.len() == (f.resolution * f.resolution) as usize
            && f.size > 0.0
    }) else {
        *slot = None;
        return None;
    };
    if slot.as_ref().is_none_or(|(r, ..)| *r != f.resolution) {
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("water heights"),
            size: wgpu::Extent3d {
                width: f.resolution,
                height: f.resolution,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::R32Float,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let view = texture.create_view(&Default::default());
        *slot = Some((f.resolution, texture, view));
    }
    let (_, texture, _) = slot.as_ref().expect("made above");
    crate::traffic::write_texture(
        queue,
        texture.as_image_copy(),
        bytemuck::cast_slice(&f.heights),
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(f.resolution * 4),
            rows_per_image: None,
        },
        wgpu::Extent3d {
            width: f.resolution,
            height: f.resolution,
            depth_or_array_layers: 1,
        },
    );
    Some(f)
}
