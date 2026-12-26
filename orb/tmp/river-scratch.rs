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
use glam::{DVec2, Vec2, Vec3, Vec3Swizzles};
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
/// skirt's edge ([`SKIRT`] of it either side) on the water's (0.5), meeting
/// the curtain's edges.
const LIP_NARROW: f32 = 0.5 / SKIRT;
/// How far from its middle the ribbon's skirts reach, over its width.
const SKIRT: f32 = 0.65;
const SKIRT_DEPTH: f32 = 0.35;
/// Water this deep where its section ends (m) has met no bank yet: from the
/// first on its skirt sinks less, and at the second it runs on level.
const UNMET: [f32; 2] = [0.02, 0.06];

/// The course sampled for the ribbon, eased over its width ([`ease`]): per
/// point its place, where it lies between the river's own points (the
/// segment and how far along it, for its width, speed, whiteness and depth),
/// its distance along the water (a fall's step none), and the first point of
/// each reach.
struct Course {
    points: Vec<Vec3>,
    station: Vec<(usize, f32)>,
    along: Vec<f64>,
    reaches: Vec<usize>,
}

impl Course {
    /// `river` every metre at most (a course longer than [`MAX_ROWS`]
    /// metres more coarsely), each reach above a fall ending its brink's
    /// run upstream of the lip (at the lip where it is one of `lips`), each
    /// one below starting under the lip with a section of its foot's own
    /// station.
    fn of(river: &River, lips: &[usize]) -> Course {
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
                if !lips.contains(&seg) {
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
            reach.truncate(MAX_ROWS - start);
            let mut last = reach[0].0;
            for &(p, s) in &reach {
                distance += f64::from(last.xz().distance(p.xz()));
                last = p;
                out.along.push(distance);
                out.station.push(s);
            }
            // A course laid along a lattice jogs in less than its own width:
            // its sections would cross within the water and leave the inside
            // of each jog bare. Eased twice over that width, it turns no
            // tighter than the ribbon is wide.
            let half: Vec<f64> = (start..out.along.len())
                .map(|i| f64::from(SKIRT * out.at(river.widths(), i)))
                .collect();
            let mut line: Vec<DVec2> = reach.iter().map(|(p, _)| p.xz().as_dvec2()).collect();
            ease(&mut line, &half);
            ease(&mut line, &half);
            out.points.extend(
                line.iter()
                    .zip(&reach)
                    .map(|(at, (p, _))| Vec3::new(at.x as f32, p.y, at.y as f32)),
            );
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

/// `line` with each point at the mean of what lies within its `half` (m) of
/// it, as much either side. The ends stay where they are.
fn ease(line: &mut Vec<DVec2>, half: &[f64]) {
    let mut along = vec![0.0f64];
    // The line summed over its length, to each point.
    let mut sums = vec![DVec2::ZERO];
    for (k, w) in line.windows(2).enumerate() {
        let run = w[0].distance(w[1]);
        along.push(along[k] + run);
        sums.push(sums[k] + 0.5 * (w[0] + w[1]) * run);
    }
    let last = line.len() - 1;
    let sum = |s: f64| {
        let b = along.partition_point(|&a| a < s).clamp(1, last);
        let (a, run) = (b - 1, along[b] - along[b - 1]);
        let past = s - along[a];
        let at = line[a].lerp(line[b], past / run.max(1e-12));
        sums[a] + 0.5 * (line[a] + at) * past
    };
    *line = (0..=last)
        .map(|k| {
            let half = half[k].min(along[k]).min(along[last] - along[k]);
            if half < 1e-3 {
                return line[k];
            }
            (sum(along[k] + half) - sum(along[k] - half)) / (2.0 * half)
        })
        .collect();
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
    spots: Vec<Option<Spot>>,
    /// The ground under those off the channel, where it is known.
    ground: Vec<Option<f32>>,
    reaches: Vec<Reach>,
}

/// Where a vertex reads the water.
struct Spot {
    at: Place,
    /// Up and down the course from it, as many [`RUN_STEP`]s away as the
    /// water was last deep: found again only once that changes.
    beside: Option<(u32, [Option<Place>; 2])>,
}

/// What the distance to a spot's two sides is rounded to (m).
const RUN_STEP: f32 = 0.02;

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
    let mut sweep = sweep(&river, Course::of(&river, &[]));
    let mesh = ribbon(&river, &mut sweep);
    let course = &sweep.course;
    assert_eq!(course.reaches.len(), 2);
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
    let mut sweep = sweep(&river, Course::of(&river, &[]));
    let mesh = ribbon(&river, &mut sweep);
    let course = &sweep.course;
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
    let map = ribbon(&river, &mut sweep(&river, Course::of(&river, &[]))).flow;
    for row in map.as_chunks::<{ ACROSS as usize }>().0 {
        let velocity = |i: usize| row[i].map(og_core::half::f16_to_f32);
        assert_eq!(velocity(0)[0], 0.0);
        assert_eq!(velocity(row.len() - 1)[0], 0.0);
        let mid = velocity(row.len() / 2);
        assert!(mid[0] < -0.99);
        assert_eq!(mid[1], 0.0);
    }
}

/// A course that jogs sideways in less than its width, as one laid along a
/// lattice does, is covered from bank to bank all the way round the jog.
#[test]
fn a_ribbon_covers_the_inside_of_a_jog_narrower_than_the_river() {
    let points = [
        [0., 0.],
        [0., 2.],
        [0.01, 2.13],
        [0.04, 2.3],
        [0.1, 2.45],
        [0.2, 2.58],
        [0.23, 2.7],
        [0.25, 2.9],
        [0.25, 6.],
    ]
    .map(|[x, z]| Vec3::new(x, 0., z));
    let width = 2.3;
    let river = River::new(&points, width, 1.).unwrap();
    let sweep = sweep(&river, Course::of(&river, &[]));
    let covered = |p: Vec2| {
        sweep.indices.as_chunks::<3>().0.iter().any(|t| {
            let [a, b, c] = t.map(|i| Vec3::from(sweep.vertices[i as usize].position).xz());
            let side = |a: Vec2, b: Vec2| (b - a).perp_dot(p - a);
            let sides = [side(a, b), side(b, c), side(c, a)];
            sides.iter().all(|s| *s >= -1e-6) || sides.iter().all(|s| *s <= 1e-6)
        })
    };
    for k in 0..200 {
        let z = 1. + 3. * k as f32 / 199.;
        for x in [-0.9, -0.5, 0., 0.7, 1.1] {
            assert!(covered(Vec2::new(x, z)), "{x} {z}");
        }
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
    let mesh = ribbon(&river, &mut sweep(&river, Course::of(&river, &[])));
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

/// A pool on a shelf, its ground falling 5 m away along one side: the ribbon
/// goes down to it there, and leaves no slab over the open.
#[test]
fn a_pool_beside_lower_ground_leaves_no_edge_in_the_air() {
    use og_env::river::Station;
    let stations = [0.0, 40.0].map(|x| Station {
        at: Vec3::new(x, 10.0, 0.0),
        width: 8.0,
        depth: 1.0,
        speed: 0.5,
        white: 0.0,
        flow: None,
    });
    let bed = |p: Vec3| match p.z {
        z if z > 4.5 => 5.0,
        z if z < -4.0 => 11.0,
        _ => 9.0,
    };
    let river = River::over_bed(&stations, Some(&bed)).unwrap();
    let mut sweep = sweep(&river, Course::of(&river, &[]));
    let made = ribbon(&river, &mut sweep);
    for row in made.vertices.as_chunks::<SECTION>().0 {
        for skirt in [row[0], row[SECTION - 1]] {
            let [x, y, z] = skirt.position;
            assert!(y < bed(Vec3::new(x, 10.0, z)), "{:?}", skirt.position);
        }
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
    let mut spots = Vec::new();
    let mut ground = Vec::new();
    let mut reaches = Vec::new();
    let u: Vec<_> = std::iter::once(0.5 - SKIRT)
        .chain((0..ACROSS).map(|k| k as f32 / (ACROSS - 1) as f32))
        .chain([0.5 + SKIRT])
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
            let spot = (1..=ACROSS as usize)
                .contains(&k)
                .then(|| river.place(at, segments.clone()))
                .flatten()
                .map(|at| Spot { at, beside: None });
            ground.push(match spot {
                Some(_) => None,
                None => river.ground_beside(at, segments.clone()),
            });
            spots.push(spot);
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
        spots,
        ground,
        reaches,
    }
}

/// `sweep` with the water of `river` in it: at the water's height, and what
/// the surface reads of its flow.
fn ribbon(river: &River, sweep: &mut Sweep) -> Ribbon {
    let Sweep {
        course,
        vertices,
        spots,
        ground: beside,
        reaches,
        ..
    } = sweep;
    let course = &*course;
    let mut vertices = vertices.clone();
    let mut flow = vec![[0; 4]; ACROSS as usize * course.points.len().max(1)];
    let top = river.top_speed().max(1.0);
    let depth = deepest(river);
    let surface = river.surface();
    let ends = reaches.iter().skip(1).map(|r| r.base);
    for (reach, end) in reaches.iter().zip(ends.chain([vertices.len()])) {
        let Range {
            start: from,
            end: to,
        } = reach.rows;
        let spots = spots[reach.base..end].as_chunks_mut::<SECTION>().0;
        let rows = vertices[reach.base..end].as_chunks_mut::<SECTION>().0;
        let beside = beside[reach.base..end].as_chunks::<SECTION>().0;
        for ((i, (row, spots)), beside) in (from..).zip(rows.iter_mut().zip(spots)).zip(beside) {
            let mut sampled = [false; SECTION];
            let mut ground = *beside;
            let mut depths = [0.0; SECTION];
            // At a lip it runs to, it draws down onto the water that leaves.
            let lip = course.ends_at_lip(i, to);
            for (k, (vertex, spot)) in row.iter_mut().zip(spots).enumerate() {
                let water = spot.as_ref().map(|spot| surface.at(&spot.at));
                ground[k] = ground[k].or_else(|| water?.dry);
                if let Some((water, spot)) =
                    water.filter(|water| water.dry.is_none()).zip(spot.as_mut())
                {
                    sampled[k] = true;
                    depths[k] = water.depth;
                    vertex.position[1] = if lip {
                        super::fall::brink_level(&water)
                    } else {
                        water.level
                    };
                    // A station on a pool lip inherits whichever segment won
                    // the projection tie. Average the longitudinal grade over
                    // a water depth instead, keeping the bend's transverse tilt.
                    let steps = ((water.depth * 0.5).clamp(0.12, 0.6) / RUN_STEP).round();
                    let run = steps * RUN_STEP;
                    let mut slope = water.slope;
                    if spot.beside.as_ref().is_none_or(|b| b.0 != steps as u32) {
                        let p = Vec3::from(vertex.position).xz();
                        let find = |way: f32| {
                            river.place(p + water.tangent * (way * run), reach.segments.clone())
                        };
                        spot.beside = Some((steps as u32, [find(-1.0), find(1.0)]));
                    }
                    let [before, after] = spot.beside.as_ref().map_or([None; 2], |(_, beside)| {
                        beside.each_ref().map(|place| {
                            let water = surface.at(place.as_ref()?);
                            water.dry.is_none().then_some(water)
                        })
                    });
                    if let (Some(before), Some(after)) = (before, after) {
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
            extend_banks(row, &sampled, &depths, &ground, lip);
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
// to the authored level. Where the ground falls away below it, as to a lower
// reach beside a pool, the ribbon goes under that, and at a `lip`, whose rock
// ends in the open, under both. Where the water still stands deep at the end of its
// section it runs on level, until the ground there rises through it.
// Keep the current zero outside the section and never bridge a dry row.
fn extend_banks(
    row: &mut [Vertex],
    sampled: &[bool],
    depths: &[f32],
    ground: &[Option<f32>],
    lip: bool,
) {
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
        let sinks = if lip || under < level {
            1.0
        } else if k != 0 && k != last {
            0.0
        } else if edge.abs_diff(k) == 1 {
            1.0 - ((depths[edge] - UNMET[0]) / (UNMET[1] - UNMET[0])).clamp(0.0, 1.0)
        } else {
            1.0
        };
        row[k].position[1] = under - SKIRT_DEPTH * sinks;
        row[k].normal = row[edge].normal;
        // Down to lower ground it faces the way it goes, not up.
        if under < level {
            let [a, b] = [edge, k].map(|k| Vec3::from(row[k].position));
            let out = (b - a).with_y(0.0);
            let slope = out * ((a.y - b.y) / out.length_squared().max(1e-6));
            row[k].normal = (slope + Vec3::Y).normalize().to_array();
        }
    }
}

/// A river's ribbon and flow map on the GPU, made once for its course.
pub(crate) struct RiverMesh {
    pub course: Arc<River>,
    sweep: Sweep,
    /// The falls it runs to the lip of, its water solved to there and no
    /// curtain taking it.
    pub lips: Vec<usize>,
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
        lips: Vec<usize>,
    ) -> RiverMesh {
        use wgpu::util::DeviceExt;
        let mut sweep = sweep(&course, Course::of(&course, &lips));
        let Ribbon { vertices, flow } = ribbon(&course, &mut sweep);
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
            lips,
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
        let data = ribbon(course, &mut self.sweep);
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
#[test]
fn scratch_shoal() {
    use og_env::river::Station;
    let text = std::fs::read_to_string("/tmp/ws-dump/0.txt").unwrap();
    let st: Vec<Station> = text.lines().filter(|l| l.starts_with('S')).map(|l| {
        let v: Vec<f32> = l.split_whitespace().skip(1).map(|x| x.parse().unwrap()).collect();
        Station { at: Vec3::new(v[0], v[1], v[2]), width: v[3], speed: v[4], white: v[5], depth: v[6], flow: Some(v[7]).filter(|q| *q >= 0.0) }
    }).collect();
    let raw = std::fs::read("/tmp/ws-dump/0.bin").unwrap();
    let mut cells = std::collections::HashMap::new();
    for c in raw.as_chunks::<12>().0 {
        let i = |k: usize| i32::from_le_bytes(c[k..k + 4].try_into().unwrap());
        cells.insert((i(0), i(4)), f32::from_le_bytes(c[8..12].try_into().unwrap()));
    }
    let bed = |p: Vec3| {
        let (x, z) = (p.x * 4.0, p.z * 4.0);
        let (i, j) = (x.floor() as i32, z.floor() as i32);
        let at = |a, b| cells.get(&(i + a, j + b)).copied().unwrap_or(p.y);
        let (u, w) = (x - x.floor(), z - z.floor());
        (at(0, 0) * (1. - u) + at(1, 0) * u) * (1. - w) + (at(0, 1) * (1. - u) + at(1, 1) * u) * w
    };
    let mut river = River::over_bed(&st, Some(&bed)).unwrap();
    let lips: Vec<usize> = river.falls().iter().map(|f| f.point).collect();
    println!("{} stations, falls {lips:?}", st.len());
    let secs: usize = std::env::var("SECS").map_or(4, |s| s.parse().unwrap());
    for _ in 0..60 * secs { river.advance(1. / 60.); }
    let mut s = sweep(&river, Course::of(&river, &lips));
    let made = ribbon(&river, &mut s);
    let surface = river.surface();
    for (r, row) in made.vertices.as_chunks::<SECTION>().0.iter().enumerate() {
        let p = Vec3::from(row[9].position);
        if !(-3.0..3.0).contains(&p.z) { continue; }
        print!("{r:4} {:6.2} {:6.2} |", p.x, p.z);
        for (k, v) in row.iter().enumerate() {
            let q = Vec3::from(v.position);
            let g = bed(q);
            let water = s.spots[r * SECTION + k].as_ref().map(|s| surface.at(&s.at));
            let tag = match water { None => 'o', Some(w) if w.dry.is_some() => 'd', _ => 'w' };
            print!(" {tag}{:.2}/{:+.2}", q.y, g - q.y);
        }
        println!();
    }
}
