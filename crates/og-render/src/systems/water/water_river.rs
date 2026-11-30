//! W5: a river's surface ([`crate::Water::river`]): the shared spline
//! ribbon (`og_worldgen::spline::ribbon`) along its centreline, its width
//! across, drawn as a surface over a mesh (uv: u
//! across from the left bank, v down the river), and a flow map of its
//! current (`og_env::river`: along the centreline, slowing to the banks)
//! over that uv. The tick floats bodies on the same record, so a floater
//! drifts with the water it is drawn on.
//!
//! The ribbon breaks at each of the river's falls ([`River::falls`]): the
//! reach above ends at the lip and the one below starts where the jet
//! lands. The fall itself is its curtain, its particles and its mist
//! (`water_fall.rs`), the pool's foam its own field (`water_pool.rs`);
//! the flow map spreads the pool's current out from under the jet. Rapids
//! the river's own course names churn white (the flow map's b).
//!
//! The width, the speed and the whiteness vary along the course: the flow
//! map's rg carries each row's speed as a share of the river's fastest,
//! which is the flow's length.

use crate::Vertex;
use glam::{Mat4, Vec2, Vec3, Vec3Swizzles};
use og_env::river::{River, bank_profile};
use og_worldgen::spline::{self, Line, Station};
use std::sync::Arc;

/// The flow map's texels across the river.
const ACROSS: u32 = 16;
/// The most rows the flow map has (one per point of the course; a longer
/// course is sampled more coarsely), and the course's sampling (m).
const MAX_ROWS: usize = 4096;
/// The share of its width a reach keeps at a fall's lip: its skirt's edge
/// (0.65 of it either side) on the water's (0.5).
const LIP_NARROW: f32 = 0.5 / 0.65;
const STEP: f32 = 1.0;

/// How far a step's crest wanders up and down the course across the
/// river, in its widths either way. Boulder steps lie oblique and bowed across a channel, not square to it
/// (Montgomery & Buffington 1997, step-pool morphology).
const CREST: f32 = 0.3;

/// A smooth noise in [-1, 1] over `across` the river (-1 to 1 bank to bank)
/// and `down` it (in widths): value noise, two octaves, so each step down
/// the course bends its own way.
fn crest(across: f32, down: f32) -> f32 {
    let octave = |x: f32, y: f32, salt: u64| {
        let (x0, y0) = (x.floor(), y.floor());
        let (fx, fy) = (x - x0, y - y0);
        let (sx, sy) = (fx * fx * (3.0 - 2.0 * fx), fy * fy * (3.0 - 2.0 * fy));
        let lattice = |i: f32, j: f32| {
            let h = og_core::hash::mix64(
                ((i as i64 as u64) << 32 ^ (j as i64 as u64 & 0xffff_ffff)) ^ salt,
            );
            og_core::hash::unit24_of64(h) * 2.0 - 1.0
        };
        let a = lattice(x0, y0) + (lattice(x0 + 1.0, y0) - lattice(x0, y0)) * sx;
        let b = lattice(x0, y0 + 1.0) + (lattice(x0 + 1.0, y0 + 1.0) - lattice(x0, y0 + 1.0)) * sx;
        a + (b - a) * sy
    };
    let (x, y) = (across + 1.0, down * 0.6);
    (octave(x * 1.2, y, 0x51) * 0.7 + octave(x * 2.9, y * 2.1, 0xa3) * 0.3).clamp(-1.0, 1.0)
}

/// A ribbon's geometry and flow map ([`ribbon`]).
#[derive(Debug, PartialEq)]
pub(crate) struct Ribbon {
    pub vertices: Vec<Vertex>,
    pub indices: Vec<u32>,
    /// rgba8 rows of [`ACROSS`] texels, the first row the river's mouth
    /// (the image's top at v 1: three.js' flipY, as flow maps are read): rg
    /// the current over the river's fastest speed (`* 0.5 + 0.5`), b how white
    /// its rapids break, a 1.
    pub flow: Vec<[u8; 4]>,
    pub rows: u32,
}

fn vertex(position: Vec3, normal: Vec3, uv: Vec2) -> Vertex {
    Vertex {
        position: position.to_array(),
        normal: normal.to_array(),
        uv: uv.to_array(),
        color: [1.0; 4],
        tangent: [0.0; 4],
    }
}

/// The river's ribbon in the surface's frame (`inverse`: the surface's
/// frame from the world), and its flow map.
pub(crate) fn ribbon(river: &River, inverse: Mat4) -> Ribbon {
    // The course every metre at most (one vertex pair and one flow row a
    // point); a course longer than MAX_ROWS metres is sampled more coarsely.
    // A fall's step is no part of the surface: the reach above ends at its
    // lip, where its curtain leaves (water_fall.rs), and the one below
    // starts at its foot, in its pool.
    let points = river.points();
    let falls = river.falls();
    let length = river.length() as f32;
    let budget = (MAX_ROWS - 1).saturating_sub(points.len() - 1).max(1);
    let step = (length / budget as f32).max(STEP);
    let mut course: Vec<Vec3> = vec![points[0]];
    // Where each course point lies between the river's own points: the
    // segment and how far along it, for its width, speed and whiteness.
    let mut station: Vec<(usize, f32)> = vec![(0, 0.0)];
    // The first course point of each reach.
    let mut reaches = vec![0usize];
    for (seg, w) in points.windows(2).enumerate() {
        if falls.iter().any(|f| f.point == seg) {
            reaches.push(course.len());
            course.push(w[1]);
            station.push((seg, 1.0));
            continue;
        }
        let pieces = (w[0].xz().distance(w[1].xz()) / step).ceil().max(1.0) as usize;
        course.extend((1..=pieces).map(|k| w[0].lerp(w[1], k as f32 / pieces as f32)));
        station.extend((1..=pieces).map(|k| (seg, k as f32 / pieces as f32)));
    }
    course.truncate(MAX_ROWS);
    station.truncate(MAX_ROWS);
    reaches.retain(|&r| r + 1 < course.len());
    let at = |v: &[f32], i: usize| {
        let (seg, t) = station[i];
        v[seg] + (v[(seg + 1).min(v.len() - 1)] - v[seg]) * t
    };
    let n = course.len();
    // The distance along the water's surface, a fall's step none.
    let mut along = vec![0.0f64; n];
    for i in 1..n {
        let step = if reaches.contains(&i) {
            0.0
        } else {
            course[i - 1].xz().distance(course[i].xz())
        };
        along[i] = along[i - 1] + f64::from(step);
    }
    let forward = |i: usize| {
        let lo = if reaches.contains(&i) {
            i
        } else {
            i.saturating_sub(1)
        };
        let hi = if reaches.contains(&(i + 1)) {
            i
        } else {
            (i + 1).min(n - 1)
        };
        (course[hi].xz() - course[lo].xz()).normalize_or(Vec2::X)
    };
    let top = river.top_speed().max(1e-6);
    // Each pool: the course point its fall lands at, and its radius.
    let pools: Vec<(usize, f32)> = falls
        .iter()
        .zip(reaches.iter().skip(1))
        .map(|(f, &r)| (r, crate::water_fall::Jet::new(*f).pool().1))
        .collect();
    // How far the pool's outflow spreads the current at a point (0 to 1):
    // radially from where the jet lands, turning down the channel over
    // the pool's radius.
    let spread = |i: usize| {
        pools
            .iter()
            .filter(|(r, _)| *r <= i)
            .map(|&(r, radius)| {
                let t = ((along[i] - along[r]) as f32 / radius.max(1e-3)).clamp(0.0, 1.0);
                (1.0 - t) * (1.0 - t)
            })
            .fold(0.0, f32::max)
    };
    // Rapids and a steep stream's steps churn as their course says (the
    // water stage's white: at each step, clearing over the pool below).
    // Their white breaks along the thread of fastest water and thins to
    // the banks (each texel across as 1 - x², a third at the banks):
    // even across, it reached both banks as one hard-edged crust.
    let rapids: Vec<f32> = (0..n).map(|i| at(river.white(), i)).collect();
    // A field's value a distance `s` (m) down the course, between its points.
    let course_at = |v: &[f32], s: f64| {
        if n < 2 {
            return v[0];
        }
        let j = along.partition_point(|&a| a <= s).clamp(1, n - 1);
        let span = (along[j] - along[j - 1]).max(1e-6);
        let t = ((s - along[j - 1]) / span).clamp(0.0, 1.0) as f32;
        v[j - 1] + (v[j] - v[j - 1]) * t
    };
    let mut flow = vec![[128u8, 128, 0, 255]; ACROSS as usize * n];
    #[allow(clippy::needless_range_loop)] // Each row reads several fields at its point.
    for i in 0..n {
        let t = forward(i);
        let side = Vec2::new(-t.y, t.x);
        let share = at(river.speeds(), i) / top;
        let width = at(river.widths(), i).max(0.1);
        let out = spread(i);
        let row = n - 1 - i;
        for k in 0..ACROSS {
            let across = -1.0 + 2.0 * (k as f32 + 0.5) / ACROSS as f32;
            // In a pool the water runs out from under the jet as well as
            // down the channel: the current across grows with the share
            // across, and the bank's slowing gives way to it.
            let f = (t * bank_profile(across) + side * (across * 1.2 * out)) * share;
            let byte = |x: f32| ((x * 0.5 + 0.5).clamp(0.0, 1.0) * 255.0).round() as u8;
            let thread = 0.3 + 0.7 * (1.0 - across * across);
            // The white read a little up or down the course across the
            // river: a step's crest wanders, so the white begins along a
            // ragged line (read straight across, every step cut the rapids
            // into tiles with a ruled edge).
            let s = along[i] + f64::from(crest(across, along[i] as f32 / width) * CREST * width);
            let white = (course_at(&rapids, s) * thread * 255.0).round() as u8;
            flow[row * ACROSS as usize + k as usize] = [byte(f.x), byte(f.y), white, 255];
        }
    }
    // The surface: per reach a level section the river's waterline across
    // (u 0 at the left bank, 1 at the right), at the water's height, its v
    // each point's flow-map row, and a skirt either side sloping down under
    // the bank, so the water's edge is where the bank rises through it and
    // never a line lying on ground at the water's height.
    let mut vertices = Vec::new();
    let mut indices = Vec::new();
    let ends: Vec<usize> = reaches.iter().skip(1).copied().chain([n]).collect();
    for (&from, &to) in reaches.iter().zip(&ends) {
        let line = Line::from_stations(
            (from..to)
                .map(|i| {
                    let t = forward(i);
                    Station {
                        at: [course[i].x, course[i].y, course[i].z].map(f64::from),
                        forward: [f64::from(t.x), f64::from(t.y)],
                        distance: along[i],
                    }
                })
                .collect(),
        );
        let Ok(mesh) = spline::ribbon(
            &line,
            &spline::Ribbon {
                profile: vec![[-0.65, -0.35], [-0.5, 0.0], [0.5, 0.0], [0.65, -0.35]],
                u: vec![-0.15, 0.0, 1.0, 1.15],
                u_scale: 1.0,
                v_scale: 1.0,
                from: 0.0,
                to: 0.0,
                drape: false,
                grounded: Vec::new(),
                lift: 0.0,
                follow: Vec::new(),
                // A reach ending at a fall's lip narrows over its last width
                // until its skirt (0.65 of it either side) meets the
                // curtain's edges: there is no bank there to hide it, and a
                // full skirt stood out over the drop as a plate.
                widths: (from..to)
                    .map(|i| {
                        let w = at(river.widths(), i);
                        let lip = if to < n {
                            let left = (along[to - 1] - along[i]) as f32 / w.max(0.1);
                            1.0 - (1.0 - LIP_NARROW) * (1.0 - left.clamp(0.0, 1.0))
                        } else {
                            1.0
                        };
                        [along[i], f64::from(w * lip)]
                    })
                    .collect(),
                v: (from..to)
                    .map(|i| [along[i], (i as f64 + 0.5) / n as f64])
                    .collect(),
            },
            None,
        ) else {
            continue;
        };
        let base = vertices.len() as u32;
        vertices.extend(
            mesh.positions
                .as_chunks::<3>()
                .0
                .iter()
                .zip(mesh.normals.as_chunks::<3>().0)
                .zip(mesh.uvs.as_chunks::<2>().0)
                .map(|((p, nn), uv)| {
                    let ln = inverse
                        .transform_vector3(Vec3::from(*nn))
                        .normalize_or(Vec3::Y);
                    vertex(
                        inverse.transform_point3(Vec3::from(*p)),
                        ln,
                        Vec2::from(*uv),
                    )
                }),
        );
        indices.extend(mesh.indices.iter().map(|i| i + base));
    }
    Ribbon {
        vertices,
        indices,
        flow,
        rows: n as u32,
    }
}

/// A river's ribbon on the GPU, for the surface's frame it was built in.
pub(crate) struct RiverMesh {
    pub river: Arc<River>,
    pub model: Mat4,
    pub vertices: wgpu::Buffer,
    pub indices: wgpu::Buffer,
    pub count: u32,
    _flow: wgpu::Texture,
    pub flow: wgpu::TextureView,
    /// Its falls' curtains (`water_fall.rs`): vertices, indices, count.
    pub falls: Option<(wgpu::Buffer, wgpu::Buffer, u32)>,
    /// Its pools' foam (`water_pool.rs`), where compute runs.
    pub pools: Option<crate::water_pool::Pools>,
}

impl RiverMesh {
    pub(crate) fn new(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        river: Arc<River>,
        model: Mat4,
        pools: Option<&crate::water_pool::PoolPipeline>,
    ) -> RiverMesh {
        use wgpu::util::DeviceExt;
        let r = ribbon(&river, model.inverse());
        let vertices = crate::buffer_init(
            device,
            queue,
            &wgpu::util::BufferInitDescriptor {
                label: Some("river"),
                contents: bytemuck::cast_slice(&r.vertices),
                usage: wgpu::BufferUsages::VERTEX,
            },
        );
        let indices = crate::buffer_init(
            device,
            queue,
            &wgpu::util::BufferInitDescriptor {
                label: Some("river"),
                contents: bytemuck::cast_slice(&r.indices),
                usage: wgpu::BufferUsages::INDEX,
            },
        );
        let flow = device.create_texture_with_data(
            queue,
            &wgpu::TextureDescriptor {
                label: Some("river flow"),
                size: wgpu::Extent3d {
                    width: ACROSS,
                    height: r.rows,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba8Unorm,
                usage: wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
                texture_binding_view_dimension: None,
            },
            wgpu::util::TextureDataOrder::LayerMajor,
            bytemuck::cast_slice(&r.flow),
        );
        let view = flow.create_view(&Default::default());
        let falls = river.falls();
        let (fv, fi) = crate::water_fall::curtains(&falls, model.inverse());
        let falls = (!fi.is_empty()).then(|| {
            let buffer = |contents: &[u8], usage| {
                crate::buffer_init(
                    device,
                    queue,
                    &wgpu::util::BufferInitDescriptor {
                        label: Some("water fall"),
                        contents,
                        usage,
                    },
                )
            };
            (
                buffer(bytemuck::cast_slice(&fv), wgpu::BufferUsages::VERTEX),
                buffer(bytemuck::cast_slice(&fi), wgpu::BufferUsages::INDEX),
                fi.len() as u32,
            )
        });
        let pools =
            pools.and_then(|p| crate::water_pool::Pools::new(device, p, &river, model.inverse()));
        RiverMesh {
            river,
            model,
            vertices,
            indices,
            count: r.indices.len() as u32,
            _flow: flow,
            flow: view,
            falls,
            pools,
        }
    }

    /// Whether this ribbon is `river`'s in the frame `model`.
    pub(crate) fn fits(&self, river: &Arc<River>, model: Mat4) -> bool {
        Arc::ptr_eq(&self.river, river) && self.model == model
    }
}
