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
//! curtain takes it, or at the lip itself, where a fluid does and the
//! river solves the water up to it ([`River::resolves`]), and the one below
//! starts under that lip: the pool the jet lands in lies on behind it,
//! level, to the rock the water fell from, which rises through it as a bank
//! does. The foam field adds pool outflow at the impacts, not at the reach
//! start.
//!
//! The flow map ([`FLOW_FORMAT`], [`ACROSS`] texels across and a row per
//! point of the sampled course, read with textureLoad): rg the current in
//! the frame's xz over the river's fastest (signed, so zero is exact), slowing to the
//! banks; b how white it breaks; a the depth over the river's deepest,
//! shallowing to the banks as the current slows.

use crate::Vertex;
use glam::{Vec2, Vec3, Vec3Swizzles};
use og_env::river::{Place, River};
use og_worldgen::spline::{self, Line, Station};
use std::ops::Range;
use std::sync::Arc;

/// The flow map's texels across the river.
pub(crate) const ACROSS: u32 = 16;
/// The vertices across it: one a texel and a skirt's edge either side.
const SECTION: usize = ACROSS as usize + 2;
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
const SKIRT_DEPTH: f32 = 0.35;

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
    /// run upstream of the lip (at the lip where the water is solved to it
    /// and falls as a `fluid`), each one below starting under the lip with
    /// a section of its foot's own station.
    fn of(river: &River, fluid: bool) -> Course {
        let points = river.points();
        let falls = river.falls();
        let budget = (MAX_ROWS - 1)
            .saturating_sub(points.len() - 1 + falls.len())
            .max(1);
        let budget_step = river.length() as f32 / budget as f32;
        // Each reach: its points and their stations.
        let mut reaches: Vec<Vec<(Vec3, (usize, f32))>> = vec![vec![(points[0], (0, 0.0))]];
        for (seg, w) in points.windows(2).enumerate() {
            if let Some(f) = falls.iter().find(|f| f.point == seg) {
                if !(fluid && river.resolves(seg)) {
                    trim(
                        reaches.last_mut().expect("one at least"),
                        super::fall::brink_run(f),
                    );
                }
                reaches.push(vec![(w[1], (seg, 1.0))]);
                continue;
            }
            // Resolve bed-driven changes along the current as finely as
            // across it, without exhausting the rows before the mouth.
            let width = river.widths()[seg].min(river.widths()[seg + 1]);
            let step = (width / ACROSS as f32).min(STEP).max(budget_step);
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
        for mut reach in reaches {
            if reach.len() < 2 {
                continue;
            }
            // A fall's foot: the end of the segment that drops to it.
            let (foot, station) = reach[0];
            if station.1 == 1.0 {
                let lip = points[station.0];
                reach.insert(0, (Vec3::new(lip.x, foot.y, lip.z), station));
            }
            let start = out.points.len();
            if start + 1 >= MAX_ROWS {
                break;
            }
            out.reaches.push(start);
            // Each sweep starts at distance zero. A global arc length would
            // insert a duplicate first section below every waterfall.
            let mut distance = 0.0;
            for (p, s) in reach.into_iter().take(MAX_ROWS - start) {
                let step = match out.points.last() {
                    Some(q) if out.points.len() > start => f64::from(q.xz().distance(p.xz())),
                    _ => 0.0,
                };
                distance += step;
                out.along.push(distance);
                out.points.push(p);
                out.station.push(s);
            }
        }
        out
    }

    /// `v` (one value per river point) at sampled point `i`.
    fn at(&self, v: &[f32], i: usize) -> f32 {
        let (seg, t) = self.station[i];
        v[seg] + (v[(seg + 1).min(v.len() - 1)] - v[seg]) * t
    }

    /// Whether point `i` is the lip a reach ending before point `to` runs to.
    fn ends_at_lip(&self, i: usize, to: usize) -> bool {
        to < self.points.len() && i == to - 1 && self.station[i].1 == 1.0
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

/// The ribbon along a course before any water is in it: what a tick leaves
/// as it is.
struct Sweep {
    course: Course,
    vertices: Vec<Vertex>,
    indices: Vec<u32>,
    /// Where each vertex reads the water: None on the skirts and off the
    /// channel.
    places: Vec<Option<Place>>,
    reaches: Vec<Reach>,
}

/// A reach's first vertex and row, the last row's end and the river's
/// segments it lies on.
struct Reach {
    base: usize,
    rows: Range<usize>,
    segments: Range<usize>,
}

struct Ribbon {
    vertices: Vec<Vertex>,
    flow: Vec<[u16; 4]>,
}

#[test]
fn each_reach_has_one_section_per_flow_row() {
    let river = River::new(
        &[
            Vec3::ZERO,
            Vec3::X * 12.,
            Vec3::new(13., -6., 0.),
            Vec3::new(24., -6., 0.),
        ],
        3.,
        2.,
    )
    .unwrap();
    let sweep = sweep(&river, Course::of(&river, false));
    let course = &sweep.course;
    assert_eq!(course.reaches.len(), 2);
    let mesh = ribbon(&river, &sweep);
    assert_eq!(
        mesh.vertices.len(),
        course.points.len() * (ACROSS as usize + 2)
    );
}

#[test]
fn a_pool_lies_level_from_under_its_lip_to_where_the_jet_lands() {
    // The jet lands 3 m out.
    let river = River::new(
        &[
            Vec3::Y * 6.,
            Vec3::new(12., 6., 0.),
            Vec3::X * 15.,
            Vec3::X * 27.,
        ],
        3.,
        2.,
    )
    .unwrap();
    let sweep = sweep(&river, Course::of(&river, false));
    let course = &sweep.course;
    let mesh = ribbon(&river, &sweep);
    let row = ACROSS as usize + 2;
    let pool = course.reaches[1];
    let (behind, rest) = mesh.vertices[pool * row..].split_at(row);
    let middle = |row: &[Vertex]| {
        0.5 * (Vec3::from(row[1].position) + Vec3::from(row[ACROSS as usize].position))
    };
    assert!(middle(behind).xz().distance(Vec2::X * 12.) < 1e-3);
    assert!(middle(rest).xz().distance(Vec2::X * 15.) < 1e-3);
    for (a, b) in behind.iter().zip(rest) {
        assert_eq!(a.position[1], b.position[1]);
    }
    let texels = &mesh.flow[pool * ACROSS as usize..][..2 * ACROSS as usize];
    let (still, foot) = texels.split_at(ACROSS as usize);
    for (a, b) in still.iter().zip(foot) {
        assert_eq!((a[0], a[1], a[3]), (0, 0, b[3]));
    }
}

#[test]
fn straight_channel_has_no_cross_current_or_bank_drift() {
    let river = River::new(&[Vec3::ZERO, -Vec3::X * 8.0], 4.0, 2.0).unwrap();
    let map = ribbon(&river, &sweep(&river, Course::of(&river, false))).flow;
    for row in map.as_chunks::<{ ACROSS as usize }>().0 {
        let velocity = |i: usize| row[i].map(og_core::half::f16_to_f32);
        assert_eq!(velocity(0)[0], 0.0);
        assert_eq!(velocity(row.len() - 1)[0], 0.0);
        let mid = velocity(row.len() / 2);
        assert!(mid[0] < -0.99);
        assert_eq!(mid[1], 0.0);
    }
}

#[test]
fn a_short_chute_turns_both_shoulders_and_tracks_the_solved_waterline() {
    let river = River::new(
        &[
            Vec3::ZERO,
            Vec3::X * 2.,
            Vec3::new(2.3, -0.2, 0.),
            Vec3::new(4.3, -0.2, 0.),
        ],
        2.,
        1.,
    )
    .unwrap();
    let mesh = ribbon(&river, &sweep(&river, Course::of(&river, false)));
    let mut shoulders = 0;
    for row in mesh.vertices.as_chunks::<{ ACROSS as usize + 2 }>().0 {
        let v = &row[row.len() / 2];
        let x = v.position[0];
        let p = Vec2::new(x, v.position[2]);
        let water = river.on_reach(p, 0..3).unwrap();
        assert_eq!(v.position[1], water.level);
        if (x - 2.).abs() < 0.001 || (x - 2.3).abs() < 0.001 {
            shoulders += 1;
            assert!(v.normal[0] > 0.05 && v.normal[0] < 0.54);
            for (bank, edge) in [(0, 1), (row.len() - 1, row.len() - 2)] {
                assert_eq!(row[bank].normal, row[edge].normal);
                let drop = row[edge].position[1] - row[bank].position[1];
                assert!((drop - SKIRT_DEPTH).abs() < 1e-5);
            }
        }
    }
    assert_eq!(shoulders, 2);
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

/// `course` swept over `river`: per reach a level section the river's
/// waterline across (u 0 at the left bank, 1 at the right), its v each
/// point's flow-map row over the last row, and a skirt either side sloping
/// down under the bank, so the water's edge is where the bank rises through
/// it and never a line lying on ground at the water's height. A reach ending
/// where a curtain takes it narrows over its last width until its skirt
/// meets the curtain's edges: there is no bank there to hide it.
fn sweep(river: &River, course: Course) -> Sweep {
    let n = course.points.len();
    let last_row = (n.max(2) - 1) as f64;
    let mut vertices = Vec::new();
    let mut indices = Vec::new();
    let mut places = Vec::new();
    let mut reaches = Vec::new();
    let u: Vec<_> = std::iter::once(-0.15)
        .chain((0..ACROSS).map(|k| k as f32 / (ACROSS - 1) as f32))
        .chain([1.15])
        .collect();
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
                profile: u
                    .iter()
                    .map(|&x| {
                        [
                            x - 0.5,
                            if (0.0..=1.0).contains(&x) {
                                0.0
                            } else {
                                -SKIRT_DEPTH
                            },
                        ]
                    })
                    .collect(),
                u: u.clone(),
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
                        let lip = if to < n && course.station[to - 1].1 < 1.0 {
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
        let base = vertices.len();
        let (seg, t) = course.station[from];
        let segments = (seg + usize::from(t == 1.0))..course.station[to - 1].0 + 1;
        // Sample the actual section after the sweep has clipped its inner
        // bank. Coincident vertices at a bend must carry the same current.
        for (j, p) in mesh.positions.as_chunks::<3>().0.iter().enumerate() {
            let p = Vec3::from(*p);
            let (row, k) = (from + j / SECTION, j % SECTION);
            // At a lip it runs to, a hair short of it, so on the reach.
            let at = p.xz()
                - if course.ends_at_lip(row, to) {
                    0.001 * course.forward(row)
                } else {
                    Vec2::ZERO
                };
            places.push(
                (1..=ACROSS as usize)
                    .contains(&k)
                    .then(|| river.place(at, segments.clone()))
                    .flatten(),
            );
            vertices.push(vertex(
                p,
                Vec3::from_slice(&mesh.normals[3 * j..]),
                Vec2::from_slice(&mesh.uvs[2 * j..]),
            ));
        }
        indices.extend(mesh.indices.iter().map(|i| i + base as u32));
        reaches.push(Reach {
            base,
            rows: from..to,
            segments,
        });
    }
    Sweep {
        course,
        vertices,
        indices,
        places,
        reaches,
    }
}

/// `sweep` with the water of `river` in it: at the water's height, and what
/// the surface reads of its flow.
fn ribbon(river: &River, sweep: &Sweep) -> Ribbon {
    let course = &sweep.course;
    let mut vertices = sweep.vertices.clone();
    let mut flow = vec![[0; 4]; ACROSS as usize * course.points.len().max(1)];
    let top = river.top_speed().max(1.0);
    let depth = deepest(river);
    let surface = river.surface();
    let ends = sweep.reaches.iter().skip(1).map(|r| r.base);
    for (reach, end) in sweep.reaches.iter().zip(ends.chain([vertices.len()])) {
        let Range {
            start: from,
            end: to,
        } = reach.rows;
        let beside = |p| {
            river
                .place(p, reach.segments.clone())
                .map(|place| surface.at(&place))
                .filter(|water| water.dry.is_none())
        };
        let places = sweep.places[reach.base..end].chunks_exact(SECTION);
        let rows = vertices[reach.base..end].chunks_exact_mut(SECTION);
        for (i, (row, places)) in (from..).zip(rows.zip(places)) {
            let mut sampled = [false; SECTION];
            let mut ground = [None; SECTION];
            // At a lip it runs to, it draws down onto the water that leaves.
            let lip = course.ends_at_lip(i, to);
            for (k, (vertex, place)) in row.iter_mut().zip(places).enumerate() {
                let water = place.as_ref().map(|place| surface.at(place));
                ground[k] = water.and_then(|water| water.dry);
                if let Some(water) = water.filter(|water| water.dry.is_none()) {
                    sampled[k] = true;
                    vertex.position[1] = if lip {
                        super::fall::brink_level(&water)
                    } else {
                        water.level
                    };
                    // A station on a pool lip inherits whichever segment won
                    // the projection tie. Average the longitudinal grade over
                    // a water depth instead, keeping the bend's transverse tilt.
                    let run = (water.depth * 0.5).clamp(0.12, 0.6);
                    let offset = water.tangent * run;
                    let mut slope = water.slope;
                    let p = Vec3::from(vertex.position).xz();
                    if let (Some(before), Some(after)) = (beside(p - offset), beside(p + offset)) {
                        let grade = (after.level - before.level) / (2. * run);
                        slope += water.tangent * (grade - slope.dot(water.tangent));
                    }
                    vertex.normal = Vec3::new(-slope.x, 1.0, -slope.y).normalize().to_array();
                    let v = water.velocity / top;
                    // Head lost across a chute feeds the same whitewater field
                    // as supercritical flow, even when both pools run slowly.
                    // Over one depth, the lost potential energy adds twice
                    // the downhill grade to the squared Froude number.
                    let grade = -slope.dot(water.velocity.normalize_or_zero());
                    let breaking = ((grade - 0.04).max(0.) * 2.).sqrt().min(1.);
                    let white = course.at(river.white(), i).max(breaking)
                        * (1.0 - water.across * water.across);
                    flow[i * ACROSS as usize + k - 1] =
                        [v.x, v.y, white, water.depth / depth].map(og_core::half::f32_to_f16);
                } else if let Some(ground) = ground[k] {
                    vertex.position[1] = ground - SKIRT_DEPTH;
                }
            }
            extend_banks(row, &sampled, &ground, lip);
        }
        // Behind a fall's foot the pool stands as it does there, still.
        if course.station[from].1 == 1.0 {
            let (behind, rest) = vertices[reach.base..].split_at_mut(SECTION);
            for (v, foot) in behind.iter_mut().zip(rest) {
                v.position[1] = foot.position[1];
                v.normal = foot.normal;
            }
            let across = ACROSS as usize;
            for k in from * across..(from + 1) * across {
                let [_, _, white, depth] = flow[k + across];
                flow[k] = [0, 0, white, depth];
            }
        }
    }
    Ribbon { vertices, flow }
}

// The sweep can extend past the hydraulic section on a bend, and past the
// water where the bed stands out of it. Carry the nearest solved level on,
// into the rock that rises there and to the skirt, instead of climbing back
// to the authored level. Where the ground (known on the dry section) falls
// away below it the ribbon goes under that, and at a `lip`, whose rock ends
// in the open, under both.
// Keep the current zero outside the section and never bridge a dry row.
fn extend_banks(row: &mut [Vertex], sampled: &[bool], ground: &[Option<f32>], lip: bool) {
    let last = row.len() - 1;
    for k in (0..=last).filter(|&k| !sampled[k]) {
        let Some(edge) = (0..=last)
            .filter(|&e| sampled[e])
            .min_by_key(|e| e.abs_diff(k))
        else {
            return;
        };
        let level = row[edge].position[1];
        let under = ground[k].map_or(level, |ground| ground.min(level));
        let sinks = lip || under < level || k == 0 || k == last;
        row[k].position[1] = under - if sinks { SKIRT_DEPTH } else { 0.0 };
        row[k].normal = row[edge].normal;
    }
}

/// A river's ribbon and flow map on the GPU, made once for its course.
pub(crate) struct RiverMesh {
    pub course: Arc<River>,
    sweep: Sweep,
    /// Whether its falls are fluids.
    pub fluid: bool,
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
    pub fn new(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        course: Arc<River>,
        fluid: bool,
    ) -> RiverMesh {
        use wgpu::util::DeviceExt;
        let sweep = sweep(&course, Course::of(&course, fluid));
        let Ribbon { vertices, flow } = ribbon(&course, &sweep);
        let rows = sweep.course.points.len().max(1) as u32;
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
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
                texture_binding_view_dimension: None,
            },
            wgpu::util::TextureDataOrder::LayerMajor,
            bytemuck::cast_slice(&flow),
        );
        RiverMesh {
            top_speed: course.top_speed().max(1.0),
            deepest: deepest(&course),
            vertices: buffer(
                bytemuck::cast_slice(&vertices),
                wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            ),
            indices: buffer(
                bytemuck::cast_slice(&sweep.indices),
                wgpu::BufferUsages::INDEX,
            ),
            count: sweep.indices.len() as u32,
            flow: texture.create_view(&Default::default()),
            flow_size: [ACROSS, rows],
            sweep,
            course,
            fluid,
        }
    }

    /// Whether this is `course`'s ribbon.
    pub fn fits(&self, course: &Arc<River>) -> bool {
        Arc::ptr_eq(&self.course, course) || self.course.same_course(course)
    }

    /// A tick changes the stage and current, never the sweep's topology.
    pub fn refresh(&mut self, queue: &wgpu::Queue, course: &Arc<River>) {
        if Arc::ptr_eq(&self.course, course) {
            return;
        }
        let data = ribbon(course, &self.sweep);
        crate::traffic::write_buffer(
            queue,
            &self.vertices,
            0,
            bytemuck::cast_slice(&data.vertices),
        );
        let texture = self.flow.texture();
        crate::traffic::write_texture(
            queue,
            texture.as_image_copy(),
            bytemuck::cast_slice(&data.flow),
            wgpu::TexelCopyBufferLayout {
                bytes_per_row: Some(ACROSS * 8),
                ..Default::default()
            },
            texture.size(),
        );
        self.course = course.clone();
    }
}

#[cfg(test)]
mod scratch_probe {
    use super::*;
    fn rivers() -> Vec<(&'static str, River)> {
        let st = |x: f32, y: f32, z: f32, width: f32| og_env::river::Station {
            at: Vec3::new(x, y, z),
            width,
            speed: 1.5,
            white: 0.2,
            depth: 0.08 * width + 0.2,
        };
        let rock = |p: Vec3| {
            p.y - 0.7
                + 1.3 * ((p.x * 0.9).sin() * (p.z * 1.1 + 0.4 * p.x).sin() - 0.35).max(0.0)
                + 0.1 * (p.z * 3.).sin()
        };
        let bend = |n: usize, w: f32| {
            (0..=n)
                .map(|i| {
                    let x = i as f32 * 4.;
                    st(x, -0.006 * x, 6. * (x / 14.).sin(), w)
                })
                .collect::<Vec<_>>()
        };
        let mut falls = bend(10, 6.);
        let last = falls.last().unwrap().at;
        falls.push(st(last.x + 2.5, last.y - 9., last.z, 7.));
        for i in 1..=10 {
            falls.push(st(
                last.x + 2.5 + 4. * i as f32,
                last.y - 9. - 0.02 * i as f32,
                last.z + 5. * (i as f32 * 0.4).sin(),
                7.,
            ));
        }
        vec![
            (
                "rocks 40 m",
                River::over_bed(&bend(10, 6.), Some(&rock)).unwrap(),
            ),
            (
                "rocks 100 m",
                River::over_bed(&bend(25, 7.), Some(&rock)).unwrap(),
            ),
            ("falls 80 m", River::over_bed(&falls, Some(&rock)).unwrap()),
            ("falls no bed", River::stations(&falls).unwrap()),
            (
                "flat",
                River::new(&[Vec3::ZERO, Vec3::X * 60.], 5., 2.).unwrap(),
            ),
        ]
    }
    thread_local!(static SW: std::cell::RefCell<Option<Sweep>> = const { std::cell::RefCell::new(None) });
    fn bytes(r: &Ribbon, sw: &Sweep) -> Vec<u8> {
        let mut b = bytemuck::cast_slice::<_, u8>(&r.vertices).to_vec();
        b.extend_from_slice(bytemuck::cast_slice(&sw.indices));
        b.extend_from_slice(bytemuck::cast_slice(&r.flow));
        b
    }
    #[test]
    fn scratch_probe() {
        let p50 = |f: &mut dyn FnMut()| {
            let mut v: Vec<f32> = (0..15)
                .map(|_| {
                    let t = std::time::Instant::now();
                    f();
                    t.elapsed().as_secs_f32() * 1e3
                })
                .collect();
            v.sort_by(f32::total_cmp);
            v[7]
        };
        for (name, mut river) in rivers() {
            for fluid in [false, true] {
                SW.set(None);
                for tick in 0..=120 {
                    if tick % 40 == 0 {
                        let sw = SW.with_borrow_mut(|m| {
                            m.take()
                                .unwrap_or_else(|| sweep(&river, Course::of(&river, fluid)))
                        });
                        let out = bytes(&ribbon(&river, &sw), &sw);
                        SW.set(Some(sw));
                        let path =
                            format!("/tmp/ribbon-base/{}-{fluid}-{tick}", name.replace(' ', "_"));
                        match std::fs::read(&path) {
                            Ok(b) => eprintln!("SAME {name} {fluid} {tick} {}", b == out),
                            Err(_) => {
                                std::fs::create_dir_all("/tmp/ribbon-base").unwrap();
                                std::fs::write(&path, &out).unwrap();
                            }
                        }
                    }
                    river.advance(1. / 60.);
                }
            }
            let course = sweep(&river, Course::of(&river, true));
            let n = ribbon(&river, &course).vertices.len();
            let sweep = p50(&mut || {
                std::hint::black_box(sweep(&river, Course::of(&river, true)));
            });
            let all = p50(&mut || {
                std::hint::black_box(ribbon(&river, &course));
            });
            let pts: Vec<Vec2> = ribbon(&river, &course)
                .vertices
                .iter()
                .map(|v| Vec2::new(v.position[0], v.position[2]))
                .collect();
            let reach = p50(&mut || {
                for &p in &pts {
                    std::hint::black_box(river.at(p));
                }
            });
            let step = p50(&mut || {
                std::hint::black_box(&mut river.clone()).advance(1. / 60.);
            });
            eprintln!(
                "COST {name}: vertices {n} course {sweep:.2} ribbon {all:.2} one at() each {reach:.2} solve {step:.2} ms"
            );
        }
    }
}
