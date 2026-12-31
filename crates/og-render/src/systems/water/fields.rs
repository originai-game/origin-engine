//! What the frame's own fields read of its bodies: the seabeds' textures
//! and the rivers' ribbons and flow maps (each made once for its record),
//! the foam field's frame (the nearest sea, the rivers' and lakes'
//! outlines, the falls' impacts, the disturbance, the wind and the rain)
//! and the caustics' grid under the nearest body with caustics.

use super::bodies::{shore_map, shore_view};
use super::body::{LakeOutline, WaterBody, WaterForm};
use super::caustics::{CausticsPass, caustic_body, caustic_grid};
use super::foam::{FoamBinding, FoamFrame, FoamMesh, FoamSea};
use super::prepare::{WaterFrame, WaterRenderer, nearest_sea};
use super::quality::WaterQuality;
use super::river::RiverMesh;
use glam::{Mat4, Vec2, Vec3};
use std::sync::Arc;

impl WaterRenderer {
    /// The seabeds' textures and the rivers' ribbons of this frame's
    /// `bodies`, each made once for its record and shared across views.
    pub(super) fn maps(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        bodies: &[WaterBody],
        view: og_env::river::SurfaceView<'_>,
    ) {
        let shores: Vec<&Arc<og_env::ocean::Shore>> = bodies
            .iter()
            .filter_map(|b| super::shore::sea_shore(b).map(|s| &s.field))
            .collect();
        self.shores
            .retain(|(f, _)| shores.iter().any(|g| Arc::ptr_eq(f, g)));
        for f in shores {
            if !self.shores.iter().any(|(g, _)| Arc::ptr_eq(f, g)) {
                let view = super::shore::shore_texture(device, queue, f);
                self.shores.push((f.clone(), view));
            }
        }
        // Each river's course, and the lips its own surface runs to.
        let courses: Vec<(&Arc<og_env::river::River>, Vec<usize>)> = bodies
            .iter()
            .enumerate()
            .filter_map(|(i, b)| match &b.form {
                WaterForm::River(r) => {
                    let bare = self.falls_frame.bare(i).iter().copied();
                    Some((&r.course, bare.filter(|&p| r.course.resolves(p)).collect()))
                }
                _ => None,
            })
            .collect();
        self.rivers
            .retain(|m| courses.iter().any(|(c, lips)| m.lips == *lips && m.fits(c)));
        for (c, lips) in &courses {
            if !self.rivers.iter().any(|m| m.fits(c)) {
                self.rivers
                    .push(RiverMesh::new(device, queue, (*c).clone(), lips.clone()));
            }
        }
        let mut layings: Vec<_> = self.rivers.iter_mut().map(|m| &mut m.laying).collect();
        og_lanes::for_each_mut(og_lanes::Site::Water, &mut layings, 1, |laying| {
            if let Some((i, (course, _))) = courses
                .iter()
                .enumerate()
                .find(|(_, (c, _))| laying.fits(c))
            {
                let mut staggered = view;
                staggered.tick = view.tick.wrapping_add(i as u64);
                laying.follow(course, staggered);
            }
        });
        for mesh in &mut self.rivers {
            mesh.upload(queue);
        }
    }

    /// The foam field brought to the frame: the nearest sea's whitecaps and
    /// shore, the rivers' ribbons, the lakes' outlines, the falls' impacts,
    /// the disturbance's foam and the rain.
    pub(super) fn prepare_foam(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        bodies: &[WaterBody],
        frame: &WaterFrame<'_>,
        quality: &WaterQuality,
    ) -> FoamBinding {
        let scene = frame.scene;
        let eye = scene.frame.camera.position;
        let sea = nearest_sea(bodies, eye).and_then(|i| {
            let (view, gpu) = self.waves.field(i)?;
            let shore = super::shore::sea_shore(&bodies[i]);
            Some(FoamSea {
                waves: view,
                gpu,
                held: self.waves.held(i),
                level: bodies[i].transform.w_axis.y,
                stirred: self.stir.first().is_some_and(|s| s.covers(i, &bodies[i])),
                seabed: shore_view(&self.shores, &bodies[i]),
                seabed_at: shore.map_or([0.0; 4], shore_map),
                seabed_size: shore.map_or([0; 2], |s| [s.field.columns, s.field.rows]),
            })
        });
        let lake_meshes: Vec<_> = bodies
            .iter()
            .filter_map(|b| match &b.form {
                WaterForm::Lake(l) => match &l.outline {
                    LakeOutline::Mesh { mesh, .. } => {
                        (frame.mesh_buffers)(*mesh).map(|(v, i, first_index, n, base)| {
                            (v, i, first_index, n, base, b.transform)
                        })
                    }
                    LakeOutline::Rect(size) => Some((
                        self.quad.0.clone(),
                        self.quad.1.clone(),
                        0,
                        6,
                        0,
                        b.transform * Mat4::from_scale(Vec3::new(size.x, 1.0, size.y)),
                    )),
                },
                _ => None,
            })
            .collect();
        let mut meshes: Vec<FoamMesh<'_>> = self
            .rivers
            .iter()
            .map(|r| FoamMesh {
                vertices: &r.vertices,
                indices: &r.indices,
                first_index: 0,
                count: r.count,
                base_vertex: 0,
                model: Mat4::IDENTITY,
                flow: Some(&r.flow),
                top_speed: r.top_speed,
                deepest: r.deepest,
            })
            .collect();
        meshes.extend(
            lake_meshes
                .iter()
                .map(|(v, i, first_index, n, base, model)| FoamMesh {
                    vertices: v,
                    indices: i,
                    first_index: *first_index,
                    count: *n,
                    base_vertex: *base,
                    model: *model,
                    flow: None,
                    top_speed: 0.0,
                    deepest: 0.0,
                }),
        );
        let wind = scene.atmosphere.wind.as_ref().map_or(Vec2::ZERO, |w| {
            Vec2::new(w.direction.x, w.direction.z).normalize_or_zero() * w.speed.max(0.0)
        });
        self.foam.prepare(
            device,
            queue,
            &FoamFrame {
                drawn: scene.look.stylise.material.toon,
                quality: *quality,
                seconds: frame.seconds,
                origin: scene.frame.origin.as_dvec3(),
                eye,
                wind,
                rain: scene
                    .atmosphere
                    .weather()
                    .map_or(0.0, |w| w.rain.clamp(0.0, 1.0)),
                sea,
                meshes: &meshes,
                impacts: &self.falls_frame.impacts,
                // Every surface reads its own contact foam. The shared
                // history can advect one square of it at a time.
                disturbance: self.stir.first().map(|s| (&s.view, s.centre, s.side)),
            },
        )
    }

    /// Plans the caustics' grid under the nearest body with caustics, from
    /// its wave field.
    pub(super) fn prepare_caustics(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        bodies: &[WaterBody],
        frame: &WaterFrame<'_>,
        quality: &WaterQuality,
    ) {
        if !self.caustic_grid_drawn(bodies, quality) {
            return;
        }
        let eye = frame.scene.frame.camera.position;
        let Some(i) = caustic_body(bodies, eye) else {
            return;
        };
        let Some((view, gpu)) = self.waves.field(i) else {
            return;
        };
        let seabed = shore_view(&self.shores, &bodies[i]);
        let pass = self
            .caustics
            .get_or_insert_with(|| CausticsPass::new(device));
        pass.prepare(
            device,
            queue,
            (view, &gpu),
            (
                seabed.unwrap_or(&self.waves.no_seabed),
                super::shore::sea_shore(&bodies[i]).filter(|_| seabed.is_some()),
            ),
            caustic_grid(eye, frame.scene.frame.origin),
            frame.caustic_grid,
        );
    }
}

/// A level quad about the origin, ±0.5 along x and z (POSITION_NORMAL_UV):
/// its vertices and indices.
pub(super) fn quad(device: &wgpu::Device, queue: &wgpu::Queue) -> (wgpu::Buffer, wgpu::Buffer) {
    let corner = |x: f32, z: f32| crate::Vertex {
        position: [x, 0.0, z],
        normal: [0.0, 1.0, 0.0],
        uv: [x + 0.5, z + 0.5],
        color: [1.0; 4],
        tangent: [0.0; 4],
    };
    let vertices = [
        corner(-0.5, -0.5),
        corner(0.5, -0.5),
        corner(0.5, 0.5),
        corner(-0.5, 0.5),
    ];
    let indices: [u32; 6] = [0, 2, 1, 0, 3, 2];
    let buffer = |label: &'static str, contents: &[u8], usage| {
        crate::buffer_init(
            device,
            queue,
            &wgpu::util::BufferInitDescriptor {
                label: Some(label),
                contents,
                usage,
            },
        )
    };
    (
        buffer(
            "water quad",
            bytemuck::cast_slice(&vertices),
            wgpu::BufferUsages::VERTEX,
        ),
        buffer(
            "water quad",
            bytemuck::cast_slice(&indices),
            wgpu::BufferUsages::INDEX,
        ),
    )
}
