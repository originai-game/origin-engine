//! The bodies' draws: into the depth prepass ([`WaterRenderer::draw_prepass`])
//! and in the main pass and a reflection probe's faces
//! ([`WaterRenderer::draw`]): each body's surface, then the rivers' falls
//! (each river's curtains, then its mist), then the waterline over all of
//! it.

use super::pipelines::Geometry;
use super::prepare::WaterRenderer;
use crate::pipeline_features::Features;
use std::ops::Range;

/// A body's geometry as its draw binds it.
#[derive(Clone)]
pub(crate) enum Shape {
    /// The clipmap: the shared index list and the ranges of it the body
    /// draws (waves/clipmap.rs), no vertex buffer.
    Clip {
        indices: wgpu::Buffer,
        ranges: Vec<Range<u32>>,
    },
    /// A mesh: its vertices, indices, index count and first vertex (a mesh
    /// the meshlet pool holds starts past 0).
    Mesh {
        vertices: wgpu::Buffer,
        indices: wgpu::Buffer,
        first_index: u32,
        count: u32,
        base: i32,
    },
}

impl Shape {
    fn geometry(&self) -> Geometry {
        match self {
            Shape::Clip { .. } => Geometry::Clip,
            Shape::Mesh { .. } => Geometry::Mesh,
        }
    }

    /// Draws it into `pass` (its pipeline and group set).
    pub(super) fn draw(&self, pass: &mut wgpu::RenderPass) -> u32 {
        match self {
            Shape::Clip { indices, ranges } => {
                pass.set_index_buffer(indices.slice(..), wgpu::IndexFormat::Uint32);
                for r in ranges {
                    pass.draw_indexed(r.clone(), 0, 0..1);
                }
                ranges.len() as u32
            }
            Shape::Mesh {
                vertices,
                indices,
                first_index,
                count,
                base,
            } => {
                pass.set_vertex_buffer(0, vertices.slice(..));
                pass.set_index_buffer(indices.slice(..), wgpu::IndexFormat::Uint32);
                pass.draw_indexed(*first_index..*first_index + *count, *base, 0..1);
                1
            }
        }
    }
}

/// One body ready to draw: its index in the frame's bodies, its group,
/// its geometry and whether the waterline is drawn over it.
pub(crate) struct WaterDraw {
    pub body: usize,
    pub group: wgpu::BindGroup,
    pub shape: Shape,
    pub waterline: bool,
}

impl WaterRenderer {
    /// A face needs the whole ordered list unless every body misses it.
    /// Only rectangular lakes have this bound: clip_rest clamps the grid
    /// to the rotated rectangle, and field_displacement limits the length
    /// of its waves. A disturbance lifts the grid vertically; authored
    /// heights still need the whole list.
    pub(crate) fn in_probe_face(&self, draws: &[WaterDraw], face: &crate::frame::Frustum) -> bool {
        draws.iter().any(|d| {
            let g = &self.prepared[d.body].gpu;
            if g.body.kind[0] != super::uniform::FORM_LAKE_CLIP
                || g.form.heights[2] != 0.0
                || d.waterline
            {
                return true;
            }
            let [x, z, hx, hz] = g.waves.rect;
            let centre = glam::Vec3::new(x, g.body.model[3][1], z);
            let lift = if g.form.stir[3] > 0.0 {
                super::disturbance::MAX_LIFT * g.body.foam_color[3]
            } else {
                0.0
            };
            // Round outwards for the shader's rotation and the plane test.
            let radius = hx.hypot(hz).hypot(lift) + og_env::ocean::DETAIL_HEIGHT;
            let pad = 32.0 * f32::EPSILON * (centre.abs().max_element() + radius + 1.0);
            face.intersects_sphere(centre, radius + pad)
        })
    }

    /// Draws `draws` into the depth prepass's targets (group 0: the
    /// frame's). Returns the draw calls.
    pub(crate) fn draw_prepass(&self, pass: &mut wgpu::RenderPass, draws: &[WaterDraw]) -> u32 {
        let mut calls = 0;
        for d in draws {
            let Some(pipeline) = self.pipelines.prepass[d.shape.geometry() as usize].get() else {
                continue;
            };
            pass.set_pipeline(pipeline);
            pass.set_bind_group(1, &d.group, &[]);
            calls += d.shape.draw(pass);
        }
        calls
    }

    /// Draws the opaque bodies (group 0:
    /// the frame's or a probe face's);
    /// `marked`: in the main pass's part with the reactive target
    /// (post/reactive.rs); `gathered`: with the light the screen gathered
    /// for them ([`super::WaterFrame::gathered`]). Returns the draw calls.
    pub(crate) fn draw(
        &self,
        pass: &mut wgpu::RenderPass,
        draws: &[WaterDraw],
        features: Features,
        marked: bool,
        gathered: bool,
    ) -> u32 {
        let mut calls = 0;
        for d in draws {
            let lit = self.pipelines.lit(d.shape.geometry(), marked, gathered);
            let Some(pipeline) = lit.get(features) else {
                continue;
            };
            pass.set_pipeline(pipeline);
            pass.set_bind_group(1, &d.group, &[]);
            calls += d.shape.draw(pass);
        }
        calls
    }

    pub(crate) fn has_over(&self, draws: &[WaterDraw]) -> bool {
        !draws.is_empty()
            && (!self.falls_frame.draws.is_empty()
                || !self.plunges.is_empty()
                || draws.iter().any(|d| d.waterline))
    }

    /// Composited after opaque media: the mist and curtains take the path
    /// to the fragment, never the depth of the surface behind it.
    pub(crate) fn draw_over(
        &self,
        pass: &mut wgpu::RenderPass,
        draws: &[WaterDraw],
        marked: bool,
    ) -> u32 {
        let mut calls = 0;
        use crate::post::reactive::pick;
        if !self.falls_frame.draws.is_empty()
            && let (Some(curtain), Some(mist)) = (
                pick(&self.pipelines.curtain, marked),
                pick(&self.pipelines.mist, marked),
            )
        {
            for d in draws {
                pass.set_bind_group(1, &d.group, &[]);
                calls += self
                    .falls
                    .draw(pass, &self.falls_frame, d.body, curtain, mist);
            }
        }
        if !self.plunges.is_empty()
            && let Some(curtain) = pick(&self.pipelines.curtain, marked)
        {
            for d in draws {
                pass.set_bind_group(1, &d.group, &[]);
                calls += self.plunges.draw(pass, d.body, curtain);
            }
        }
        if draws.iter().any(|d| d.waterline)
            && let [Some(through), Some(light)] =
                self.pipelines.waterline.each_ref().map(|p| pick(p, marked))
        {
            for d in draws.iter().filter(|d| d.waterline) {
                pass.set_bind_group(1, &d.group, &[]);
                for pipeline in [through, light] {
                    pass.set_pipeline(pipeline);
                    pass.draw(0..3, 0..1);
                    calls += 1;
                }
            }
        }
        calls
    }
}
