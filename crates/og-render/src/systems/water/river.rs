//! A river's surface ([`super::body::RiverForm`]): the shared spline
//! ribbon (`og_worldgen::spline::ribbon`) along its course, its width
//! across, in the scene's frame as the course is (drawn with an identity
//! model; uv: u across from the left bank, v down the river), and its flow
//! map, the form map the surface reads over that uv (water_surface.wgsl
//! `river_at`). The tick floats bodies on the same record, so a floater
//! drifts with the water it is drawn on.
//!
//! The ribbon breaks at each of the river's falls ([`River::falls`]): the
//! reach above ends where the water starts to draw down over the brink
//! ([`super::fall::brink_run`] upstream of the lip), where the fall's
//! curtain takes it, and the one below starts where the jet lands. Over
//! its pool ([`super::fall::pool_radius`]) the flow map spreads the current
//! out from under the jet. Rapids the course names churn white.
//!
//! The flow map ([`FLOW_FORMAT`], [`ACROSS`] texels across and a row per
//! point of the sampled course, read with textureLoad): rg the current in
//! the frame's xz over the river's fastest (signed, so zero is exact), slowing to the
//! banks; b how white it breaks; a the depth over the river's deepest,
//! shallowing to the banks as the current slows.

use crate::Vertex;
use glam::{Vec2, Vec3, Vec3Swizzles};
use og_env::river::{River, bank_profile};
use og_worldgen::spline::{self, Line, Station};
use std::sync::Arc;

/// The flow map's texels across the river.
pub(crate) const ACROSS: u32 = 16;
/// The flow map's format.
pub(crate) const FLOW_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;
/// The most rows the flow map has (one per point of the sampled course; a
/// longer course is sampled more coarsely), and the course's sampling (m).
const MAX_ROWS: usize = 4096;
const STEP: f32 = 1.0;
/// The share of its width a reach keeps where it ends above a fall: its
/// skirt's edge (0.65 of it either side) on the water's (0.5), meeting the
/// curtain's edges.
const LIP_NARROW: f32 = 0.5 / 0.65;

/// How far a step's crest wanders up and down the course across the
/// river, in its widths either way. Boulder steps lie oblique and bowed
/// across a channel, not square to it (Montgomery & Buffington 1997,
/// step-pool morphology).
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

/// The course sampled for the ribbon: per point its place, where it lies
/// between the river's own points (the segment and how far along it, for
/// its width, speed, whiteness and depth), its distance along the water
/// (a fall's step none), and the first point of each reach.
struct Course {
    points: Vec<Vec3>,
    station: Vec<(usize, f32)>,
    along: Vec<f64>,
    reaches: Vec<usize>,
}

impl Course {
    /// `river` every metre at most (a course longer than [`MAX_ROWS`]
    /// metres more coarsely), each reach above a fall ending its brink's
    /// run upstream of the lip, each one below starting at the foot.
    fn of(river: &River) -> Course {
        let points = river.points();
        let falls = river.falls();
        let budget = (MAX_ROWS - 1).saturating_sub(points.len() - 1).max(1);
        let step = (river.length() as f32 / budget as f32).max(STEP);
        // Each reach: its points and their stations.
        let mut reaches: Vec<Vec<(Vec3, (usize, f32))>> = vec![vec![(points[0], (0, 0.0))]];
        for (seg, w) in points.windows(2).enumerate() {
            if let Some(f) = falls.iter().find(|f| f.point == seg) {
                trim(
                    reaches.last_mut().expect("one at least"),
                    super::fall::brink_run(f),
                );
                reaches.push(vec![(w[1], (seg, 1.0))]);
                continue;
            }
            let pieces = (w[0].xz().distance(w[1].xz()) / step).ceil().max(1.0) as usize;
            let reach = reaches.last_mut().expect("one at least");
            reach.extend((1..=pieces).map(|k| {
                let t = k as f32 / pieces as f32;
                (w[0].lerp(w[1], t), (seg, t))
            }));
        }
        let mut out = Course {
            points: Vec::new(),
            station: Vec::new(),
            along: Vec::new(),
            reaches: Vec::new(),
        };
        for reach in reaches {
            let start = out.points.len();
            if start >= MAX_ROWS {
                break;
            }
            out.reaches.push(start);
            for (p, s) in reach.into_iter().take(MAX_ROWS - start) {
                let step = match out.points.last() {
                    Some(q) if out.points.len() > start => f64::from(q.xz().distance(p.xz())),
                    _ => 0.0,
                };
                out.along
                    .push(out.along.last().copied().unwrap_or(0.0) + step);
                out.points.push(p);
                out.station.push(s);
            }
        }
        let n = out.points.len();
        out.reaches.retain(|&r| r + 1 < n);
        out
    }

    /// `v` (one value per river point) at sampled point `i`.
    fn at(&self, v: &[f32], i: usize) -> f32 {
        let (seg, t) = self.station[i];
        v[seg] + (v[(seg + 1).min(v.len() - 1)] - v[seg]) * t
    }

    /// The course's direction (xz, unit) at point `i`, within its reach.
    fn forward(&self, i: usize) -> Vec2 {
        let n = self.points.len();
        let lo = if self.reaches.contains(&i) {
            i
        } else {
            i.saturating_sub(1)
        };
        let hi = if self.reaches.contains(&(i + 1)) {
            i
        } else {
            (i + 1).min(n - 1)
        };
        (self.points[hi].xz() - self.points[lo].xz()).normalize_or(Vec2::X)
    }
}

/// `reach` cut `run` metres (along xz) short of its last point, which is a
/// fall's lip: its points past the cut dropped and the cut point added,
/// at least its first point kept.
fn trim(reach: &mut Vec<(Vec3, (usize, f32))>, run: f32) {
    let mut left = run;
    while reach.len() > 1 {
        let (b, sb) = reach[reach.len() - 1];
        let (a, sa) = reach[reach.len() - 2];
        let len = a.xz().distance(b.xz());
        if left < len {
            let t = 1.0 - left / len.max(1e-6);
            let at = if sa.0 == sb.0 {
                (sb.0, sa.1 + (sb.1 - sa.1) * t)
            } else {
                // The previous point ended its segment (t 1): this one's
                // segment from its start.
                (sb.0, sb.1 * t)
            };
            *reach.last_mut().expect("two at least") = (a.lerp(b, t), at);
            return;
        }
        left -= len;
        reach.pop();
    }
}

/// The flow map of `course` on `river` (see the module documentation):
/// rows of [`ACROSS`] texels from the course's first point, texel `k`'s
/// centre at u `k / (ACROSS - 1)`.
fn flow_map(river: &River, course: &Course) -> Vec<[u16; 4]> {
    let n = course.points.len();
    let top = river.top_speed().max(1e-6);
    let deepest = deepest(river);
    // Each pool: the point its fall lands at, and its radius.
    let pools: Vec<(usize, f32)> = river
        .falls()
        .iter()
        .zip(course.reaches.iter().skip(1))
        .map(|(f, &r)| (r, super::fall::pool_radius(f)))
        .collect();
    // How far the pool's outflow spreads the current at a point (0 to 1):
    // radially from where the jet lands, turning down the channel over the
    // pool's radius.
    let spread = |i: usize| {
        pools
            .iter()
            .filter(|(r, _)| *r <= i)
            .map(|&(r, radius)| {
                let t =
                    ((course.along[i] - course.along[r]) as f32 / radius.max(1e-3)).clamp(0.0, 1.0);
                (1.0 - t) * (1.0 - t)
            })
            .fold(0.0, f32::max)
    };
    // Rapids churn as their course says (the water stage's white, where
    // the flow runs supercritical). Their white breaks along the thread of
    // fastest water and thins to the banks (each texel across as 1 - x², a
    // third at the banks).
    let rapids: Vec<f32> = (0..n).map(|i| course.at(river.white(), i)).collect();
    // A field's value a distance `s` (m) down the course, between its points.
    let course_at = |v: &[f32], s: f64| {
        if n < 2 {
            return v[0];
        }
        let j = course.along.partition_point(|&a| a <= s).clamp(1, n - 1);
        let span = (course.along[j] - course.along[j - 1]).max(1e-6);
        let t = ((s - course.along[j - 1]) / span).clamp(0.0, 1.0) as f32;
        v[j - 1] + (v[j] - v[j - 1]) * t
    };
    let mut flow = vec![[0; 4]; ACROSS as usize * n];
    for (i, row) in flow
        .as_chunks_mut::<{ ACROSS as usize }>()
        .0
        .iter_mut()
        .enumerate()
    {
        let t = course.forward(i);
        let side = Vec2::new(-t.y, t.x);
        let share = course.at(river.speeds(), i) / top;
        let depth = course.at(river.depths(), i) / deepest;
        let width = course.at(river.widths(), i).max(0.1);
        let out = spread(i);
        for (k, texel) in row.iter_mut().enumerate() {
            let across = -1.0 + 2.0 * k as f32 / (ACROSS - 1) as f32;
            let profile = bank_profile(across);
            // In a pool the water runs out from under the jet as well as
            // down the channel: the current across grows with the share
            // across, and slows to the banks as the current down does.
            let f = (t + side * (across * 1.2 * out)) * profile * share;
            let thread = 0.3 + 0.7 * (1.0 - across * across);
            // The white read a little up or down the course across the
            // river: a step's crest wanders, so the white begins along a
            // ragged line.
            let along = course.along[i];
            let s = along + f64::from(crest(across, along as f32 / width) * CREST * width);
            *texel = [f.x, f.y, course_at(&rapids, s) * thread, depth * profile]
                .map(og_core::half::f32_to_f16);
        }
    }
    flow
}

#[test]
fn straight_channel_has_no_cross_current_or_bank_drift() {
    let river = River::new(&[Vec3::ZERO, -Vec3::X * 8.0], 4.0, 2.0).unwrap();
    let map = flow_map(&river, &Course::of(&river));
    for row in map.as_chunks::<{ ACROSS as usize }>().0 {
        let velocity = |i: usize| row[i].map(og_core::half::f16_to_f32);
        assert_eq!(velocity(0)[0], 0.0);
        assert_eq!(velocity(row.len() - 1)[0], 0.0);
        let mid = velocity(row.len() / 2);
        assert!(mid[0] < -0.99);
        assert_eq!(mid[1], 0.0);
    }
}

/// The river's deepest mid-stream depth (m), what the flow map's a is over.
fn deepest(river: &River) -> f32 {
    river
        .depths()
        .iter()
        .copied()
        .fold(0.0f32, f32::max)
        .max(1e-3)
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

/// The surface of `course` on `river`: per reach a level section the
/// river's waterline across (u 0 at the left bank, 1 at the right), at the
/// water's height, its v each point's flow-map row over the last row, and a
/// skirt either side sloping down under the bank, so the water's edge is
/// where the bank rises through it and never a line lying on ground at the
/// water's height. A reach ending above a fall narrows over its last width
/// until its skirt meets the curtain's edges: there is no bank there to
/// hide it.
fn ribbon(river: &River, course: &Course) -> (Vec<Vertex>, Vec<u32>) {
    let n = course.points.len();
    let last_row = (n.max(2) - 1) as f64;
    let mut vertices = Vec::new();
    let mut indices = Vec::new();
    let ends: Vec<usize> = course.reaches.iter().skip(1).copied().chain([n]).collect();
    for (&from, &to) in course.reaches.iter().zip(&ends) {
        let line = Line::from_stations(
            (from..to)
                .map(|i| {
                    let t = course.forward(i);
                    let p = course.points[i];
                    Station {
                        at: [p.x, p.y, p.z].map(f64::from),
                        forward: [f64::from(t.x), f64::from(t.y)],
                        distance: course.along[i],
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
                widths: (from..to)
                    .map(|i| {
                        let w = course.at(river.widths(), i);
                        let lip = if to < n {
                            let left = (course.along[to - 1] - course.along[i]) as f32 / w.max(0.1);
                            1.0 - (1.0 - LIP_NARROW) * (1.0 - left.clamp(0.0, 1.0))
                        } else {
                            1.0
                        };
                        [course.along[i], f64::from(w * lip)]
                    })
                    .collect(),
                v: (from..to)
                    .map(|i| [course.along[i], i as f64 / last_row])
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
                    vertex(
                        Vec3::from(*p),
                        Vec3::from(*nn).normalize_or(Vec3::Y),
                        Vec2::from(*uv),
                    )
                }),
        );
        indices.extend(mesh.indices.iter().map(|i| i + base));
    }
    (vertices, indices)
}

/// A river's ribbon and flow map on the GPU, made once for its course.
pub(crate) struct RiverMesh {
    pub course: Arc<River>,
    /// [`Vertex`]es (`POSITION_NORMAL_UV_LAYOUT`) in the scene's frame,
    /// u32 indices.
    pub vertices: wgpu::Buffer,
    pub indices: wgpu::Buffer,
    pub count: u32,
    /// The flow map ([`FLOW_FORMAT`]) and its texels across and rows.
    pub flow: wgpu::TextureView,
    pub flow_size: [u32; 2],
    /// The river's fastest current (m/s) and deepest depth (m), what the
    /// flow map's rg and a are over.
    pub top_speed: f32,
    pub deepest: f32,
}

impl RiverMesh {
    pub fn new(device: &wgpu::Device, queue: &wgpu::Queue, course: Arc<River>) -> RiverMesh {
        use wgpu::util::DeviceExt;
        let sampled = Course::of(&course);
        let (vertices, indices) = ribbon(&course, &sampled);
        let flow = flow_map(&course, &sampled);
        let rows = sampled.points.len().max(1) as u32;
        let buffer = |contents: &[u8], usage| {
            crate::buffer_init(
                device,
                queue,
                &wgpu::util::BufferInitDescriptor {
                    label: Some("river"),
                    contents,
                    usage,
                },
            )
        };
        let texture = device.create_texture_with_data(
            queue,
            &wgpu::TextureDescriptor {
                label: Some("river flow"),
                size: wgpu::Extent3d {
                    width: ACROSS,
                    height: rows,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: FLOW_FORMAT,
                usage: wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
                texture_binding_view_dimension: None,
            },
            wgpu::util::TextureDataOrder::LayerMajor,
            bytemuck::cast_slice(&flow),
        );
        RiverMesh {
            top_speed: course.top_speed(),
            deepest: deepest(&course),
            vertices: buffer(bytemuck::cast_slice(&vertices), wgpu::BufferUsages::VERTEX),
            indices: buffer(bytemuck::cast_slice(&indices), wgpu::BufferUsages::INDEX),
            count: indices.len() as u32,
            flow: texture.create_view(&Default::default()),
            flow_size: [ACROSS, rows],
            course,
        }
    }

    /// Whether this is `course`'s ribbon.
    pub fn fits(&self, course: &Arc<River>) -> bool {
        Arc::ptr_eq(&self.course, course)
    }
}
