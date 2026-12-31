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
//! does. Its first reach starts in the round end of its own channel, the water
//! there standing on behind its first point. The foam field adds pool outflow
//! at the impacts, not at the reach start.
//!
//! The flow map ([`FLOW_FORMAT`], [`ACROSS`] texels across and a row per
//! point of the sampled course, read with textureLoad): rg the current in
//! the frame's xz over the river's fastest (signed, so zero is exact), slowing to the
//! banks; b how white it breaks; a the depth over the river's deepest,
//! shallowing to the banks as the current slows.

use crate::Vertex;
use glam::{DVec2, Vec2, Vec3, Vec3Swizzles};
use og_env::river::{Place, River, Surface};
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
/// longer course has fewer of them where its water is solved coarsely:
/// [`thin`]), and the course's sampling (m).
const MAX_ROWS: usize = 4096;
const STEP: f32 = 1.0;
/// The share of its width a reach keeps where it ends above a fall: its
/// skirt's edge ([`SKIRT`] of it either side) on the water's (0.5), meeting
/// the curtain's edges.
const LIP_NARROW: f32 = 0.5 / SKIRT;
/// How far from its middle the ribbon's skirts reach, over its width.
const SKIRT: f32 = 0.65;
const SKIRT_DEPTH: f32 = 0.35;
/// The rows a river's head is rounded over, behind its first point.
const HEAD: usize = 6;
/// Water this deep where its section ends (m) has met no bank yet: from the
/// first on its skirt sinks less, and at the second it runs on level.
const UNMET: [f32; 2] = [0.02, 0.06];

/// The longest edge (m) of the triangles `river` is drawn in, but for the plain
/// stretches of a very long one ([`thin`]).
pub(super) fn cell(river: &River) -> f32 {
    let widest = river.widths().iter().copied().fold(0.0, f32::max);
    (widest / ACROSS as f32).min(STEP)
}

/// The course sampled for the ribbon, eased over its width ([`ease`]): per
/// point its place, where it lies between the river's own points (the
/// segment and how far along it, for its width, speed, whiteness and depth),
/// its distance along the water (a fall's step none), and the first point of
/// each reach. Its first `head` points are the river's head ([`HEAD`], none
/// where it starts by falling).
struct Course {
    points: Vec<Vec3>,
    station: Vec<(usize, f32)>,
    along: Vec<f64>,
    reaches: Vec<usize>,
    head: usize,
}

impl Course {
    /// `river` every metre at most, each reach above a fall ending its brink's
    /// run upstream of the lip (at the lip where it is one of `lips`), each
    /// one below starting under the lip with a section of its foot's own
    /// station.
    fn of(river: &River, lips: &[usize]) -> Course {
        let points = river.points();
        let falls = river.falls();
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
            // across it.
            let width = river.widths()[seg].min(river.widths()[seg + 1]);
            let step = (width / ACROSS as f32).min(STEP);
            let pieces = (w[0].xz().distance(w[1].xz()) / step).ceil().max(1.0) as usize;
            let reach = reaches.last_mut().expect("one at least");
            reach.extend((1..=pieces).map(|k| {
                let t = k as f32 / pieces as f32;
                (w[0].lerp(w[1], t), (seg, t))
            }));
        }
        thin(river, &mut reaches);
        let mut out = Course {
            points: Vec::new(),
            station: Vec::new(),
            along: Vec::new(),
            reaches: Vec::new(),
            head: 0,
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
            // The river's head: rows across a half circle its skirts reach.
            if out.points.is_empty() && station == (0, 0.0) {
                out.head = HEAD;
                let first = reach[0].0;
                let back = (first - reach[1].0).with_y(0.0).normalize_or_zero();
                let round = SKIRT * river.widths()[0];
                let rows = (0..HEAD).map(|k| (first + back * (round * head_row(k).0), station));
                reach.splice(0..0, rows);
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

/// `reaches` with no more rows than the flow map has. Those over cells the
/// water is solved on no finer than they lie apart go first, evenly: at a lip,
/// in a pool and past rocks a long river is drawn as a short one is.
fn thin(river: &River, reaches: &mut [Vec<(Vec3, (usize, f32))>]) {
    // Beside the ends and a foot of each reach, which stay, and the head.
    let most = MAX_ROWS.saturating_sub(HEAD + 3 * reaches.len()) as f32;
    if reaches.iter().map(Vec::len).sum::<usize>() as f32 <= most {
        return;
    }
    let fine: Vec<Vec<bool>> = reaches
        .iter()
        .map(|reach| {
            let segments = reach[0].1.0..reach[reach.len() - 1].1.0 + 1;
            (reach.iter().enumerate())
                .map(|(i, &(p, (seg, _)))| {
                    let (a, b) = (river.points()[seg].xz(), river.points()[seg + 1].xz());
                    let width = river.widths()[seg].min(river.widths()[seg + 1]);
                    let side = (b - a).normalize_or_zero().perp() * (0.3 * width);
                    let next = reach[(i + 1).min(reach.len() - 1)].0;
                    let apart = p.xz().distance(next.xz()).max(width / ACROSS as f32);
                    [-1.0, 0.0, 1.0].iter().any(|k| {
                        let cell = river.resolution(p.xz() + side * *k, segments.clone());
                        cell.is_some_and(|cell| cell < 1.5 * apart)
                    })
                })
                .collect()
        })
        .collect();
    let count = |is: bool| fine.iter().flatten().filter(|f| **f == is).count() as f32;
    // The plain stretches keep a quarter of the rows whatever the rest asks.
    let kept = (0.75 * most / count(true).max(1.0)).min(1.0);
    let plain = ((most - kept * count(true)) / count(false).max(1.0)).min(1.0);
    let mut sum = 0.0f64;
    for (reach, fine) in reaches.iter_mut().zip(&fine) {
        let last = reach.len() - 1;
        let mut i = 0;
        reach.retain(|_| {
            let was = sum;
            sum += f64::from(if fine[i] { kept } else { plain });
            i += 1;
            i == 1 || i == last + 1 || sum.floor() > was.floor()
        });
    }
}

/// Row `k` of a river's head: how far behind its first point it lies and how
/// wide it is, over the head's reach and the river's width.
fn head_row(k: usize) -> (f32, f32) {
    let turn = std::f32::consts::FRAC_PI_2 * k as f32 / HEAD as f32;
    (turn.cos(), turn.sin().max(0.01))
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
    parts: Vec<Section>,
}

/// The cells each vertex reads, including both probes for the normal. A
/// section shares one allocation and changes its stencil only as probes move.
#[derive(Clone, Default)]
struct Section {
    cells: Vec<u32>,
    ends: [usize; SECTION],
    /// A wet vertex can be copied unchanged, but its bed still sets the skirt.
    wet_bed: [Option<f32>; SECTION],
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
    /// How far its first section has met each bank.
    met: [f32; 2],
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
    for row in &map.as_chunks::<{ ACROSS as usize }>().0[HEAD..] {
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
    for row in &mesh.vertices.as_chunks::<SECTION>().0[HEAD..] {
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

/// A course with more rows than the flow map keeps all of them at its falls
/// and past the rocks in its bed, and is drawn to its mouth.
#[test]
fn a_long_river_is_drawn_as_finely_at_its_falls_as_a_short_one() {
    use og_env::river::Station;
    let made = |length: f32| {
        let stations: Vec<_> = (0..=(length / 4.) as usize + 10)
            .map(|k| {
                let x = 4. * k as f32;
                let (out, down) = if x > length { (2., 6.) } else { (0., 0.) };
                Station {
                    at: Vec3::new(x + out - length, 20. - down, 0.),
                    width: 4.,
                    depth: 0.4,
                    speed: 0.7,
                    white: 0.,
                    flow: Some(0.8),
                }
            })
            .collect();
        let bed = |p: Vec3| {
            let rock = 1. - (p.xz() + Vec2::X * 30.).length_squared();
            p.y - 0.4 + 0.6 * rock.max(0.)
        };
        let river = River::over_bed(&stations, Some(&bed)).unwrap();
        let course = Course::of(&river, &[river.falls()[0].point]);
        assert!(course.points.len() <= MAX_ROWS);
        course.points.iter().map(|p| p.x).collect::<Vec<_>>()
    };
    let (short, long) = (made(100.), made(3000.));
    let rows =
        |of: &[f32], from: f32, to: f32| of.iter().filter(|x| (from..=to).contains(*x)).count();
    for (from, to) in [(-3., 0.), (6.1, 9.), (-30.9, -29.1)] {
        assert_eq!(rows(&long, from, to), rows(&short, from, to), "{from} {to}");
    }
    assert_eq!(long.last(), short.last());
    // But for the fall itself.
    let gaps = long.windows(2).filter(|w| w[0] != 0.).map(|w| w[1] - w[0]);
    let widest = gaps.fold(0., f32::max);
    assert!(widest < 2.5, "{widest}");
}

/// Behind its first point a river fills the round end of its channel and goes
/// under the ground there: no edge of it is cut across the open water.
#[test]
fn a_river_starts_in_the_round_end_of_its_channel() {
    let river = River::new(&[Vec3::ZERO, Vec3::X * 12.0], 4.0, 1.0).unwrap();
    let mesh = ribbon(&river, &mut sweep(&river, Course::of(&river, &[])));
    let behind = mesh.vertices.iter().map(|v| Vec3::from(v.position));
    let (mut open, mut under) = (0, 0);
    for p in behind.filter(|p| p.x < -0.01) {
        let out = p.xz().length();
        assert!(out < SKIRT * 4.0 + 1e-3, "{p}");
        if out < 1.9 {
            open += 1;
            assert!(p.y.abs() < 1e-5, "{p}");
        } else if out > SKIRT * 4.0 - 1e-3 {
            under += 1;
            assert!(p.y < -0.9 * SKIRT_DEPTH, "{p}");
        }
    }
    assert!(open > 20 && under >= 2 * HEAD, "{open} {under}");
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
    let made = |beside: f32| {
        let bed = |p: Vec3| match p.z {
            z if z > 4.5 => beside,
            z if z < -4.0 => 11.0,
            _ => 9.0,
        };
        let river = River::over_bed(&stations, Some(&bed)).unwrap();
        let mut sweep = sweep(&river, Course::of(&river, &[]));
        let made = ribbon(&river, &mut sweep);
        let rows = made.vertices.as_chunks::<SECTION>().0.iter();
        rows.flat_map(|row| [row[0], row[SECTION - 1]])
            .filter(|v| v.position[2] > 0.0 && v.position[0] >= 0.0)
            .collect::<Vec<_>>()
    };
    for skirt in made(5.0) {
        assert!(skirt.position[1] < 5.0, "{:?}", skirt.position);
    }
    // Ground a hair under the water is its edge: no notch is cut into it.
    for skirt in made(9.98) {
        assert!(skirt.position[1] > 9.97, "{:?}", skirt.position);
        assert!(skirt.normal[1] > 0.99, "{:?}", skirt.normal);
    }
}

/// Water that lies on over a bank's low ground, past the section it is solved
/// in, runs level into the ground that rises beyond: no straight edge of it is
/// cut across the open, there or round the river's head.
#[test]
fn water_over_a_low_bank_ends_where_the_ground_rises_through_it() {
    use og_env::river::Station;
    let stations =
        [[0., 0.], [0., 2.], [0.1, 2.4], [0.25, 2.8], [0.25, 6.]].map(|[x, z]| Station {
            at: Vec3::new(x, 0., z),
            width: 2.3,
            depth: 0.5,
            speed: 0.2,
            white: 0.,
            flow: None,
        });
    let bed = |p: Vec3| match (p.x - 0.125).abs().max(-p.z) {
        out if out < 1.3 => -0.5,
        _ => 0.4,
    };
    let river = River::over_bed(&stations, Some(&bed)).unwrap();
    let mut sweep = sweep(&river, Course::of(&river, &[]));
    let made = ribbon(&river, &mut sweep);
    let mut carried = 0;
    for (row, spots) in made
        .vertices
        .as_chunks::<SECTION>()
        .0
        .iter()
        .zip(sweep.spots.as_chunks::<SECTION>().0)
    {
        for (rim, last) in [(0, 1), (SECTION - 1, SECTION - 2)] {
            let [rim, inner] = [rim, last].map(|k| Vec3::from(row[k].position));
            if bed(inner) < inner.y - 0.1 && bed(rim) > inner.y {
                carried += usize::from(spots[last].is_none());
                assert!(rim.y > inner.y - 0.05, "{rim} {inner}");
            }
        }
    }
    assert!(carried > 2 * HEAD, "{carried}");
}

/// A push on the water at one place has only the rows near it laid again, and
/// the ribbon is still the one made from the water anew.
#[test]
fn only_the_rows_whose_water_moved_are_laid_again() {
    use og_env::river::Station;
    let stations = [0., 4., 8., 60., 120.].map(|x| Station {
        at: Vec3::new(x, 0., 0.),
        width: 4.,
        depth: 0.8,
        speed: 0.,
        white: 0.,
        flow: None,
    });
    let bed = |p: Vec3| if p.z.abs() < 1.8 { -0.8 } else { 0.5 };
    let mut river = River::over_bed(&stations, Some(&bed)).unwrap();
    let mut reference = sweep(&river, Course::of(&river, &[]));
    let mut full = ribbon(&river, &mut reference);
    let mut sweep = sweep(&river, Course::of(&river, &[]));
    let mut surface = river.surface();
    let mut made = ribbon(&river, &mut sweep);
    let eye = Vec3::new(60., 2., 0.);
    assert!(!surface.follow(&river, eye, 10.));
    river.apply_impulse(Vec2::new(60., 0.), Vec2::new(0.4, 0.2));
    let mut most = 0;
    for _ in 0..30 {
        river.advance(1. / 60.);
        if surface.follow(&river, eye, 10.) {
            let laid = lay(&river, &surface, false, &mut sweep, &mut made);
            // Apply only the uploads to the previous frame, then compare
            // against a complete rebuild from the same visible readings.
            for rows in &laid {
                let vertices = rows.start * SECTION..rows.end * SECTION;
                full.vertices[vertices.clone()].copy_from_slice(&made.vertices[vertices]);
                let texels = rows.start * ACROSS as usize..rows.end * ACROSS as usize;
                full.flow[texels.clone()].copy_from_slice(&made.flow[texels]);
            }
            lay(&river, &surface, true, &mut reference, &mut made);
            assert_eq!(made.vertices, full.vertices);
            assert_eq!(made.flow, full.flow);
            most = most.max(laid.iter().map(Range::len).sum());
        }
    }
    let rows = sweep.course.points.len();
    assert!(most > 0 && most < rows / 2, "{most} of {rows}");
    let anew = ribbon(&river, &mut sweep);
    for (a, b) in made.vertices.iter().zip(&anew.vertices) {
        assert!(Vec3::from(a.position).distance(b.position.into()) < 2e-3);
        assert!(Vec3::from(a.normal).dot(b.normal.into()) > 0.999);
    }
    let half = |v: u16| og_core::half::f16_to_f32(v);
    for (a, b) in made.flow.iter().flatten().zip(anew.flow.iter().flatten()) {
        assert!((half(*a) - half(*b)).abs() < 0.03);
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
                        let head = if i < course.head { head_row(i).1 } else { 1.0 };
                        [course.along[i], f64::from(w * lip * head)]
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
        // Its first width of sections lies square to the eased line and not
        // to the channel's end: what of it lies past that reads the water there.
        let first = from + if from < course.head { course.head } else { 1 };
        let [start, next] = [0, 1].map(|k| river.points()[segments.start + k].xz());
        let onward = (next - start).normalize_or_zero();
        let begins =
            course.along[from] + f64::from((1.0 + SKIRT) * course.at(river.widths(), from));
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
            let at = if row >= first && course.along[row] < begins {
                at + onward * ((start - at).dot(onward) + 0.001).max(0.0)
            } else {
                at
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
            met: [1.0; 2],
        });
    }
    Sweep {
        parts: vec![Section::default(); n],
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
    let mut made = Ribbon {
        vertices: sweep.vertices.clone(),
        flow: vec![[0; 4]; ACROSS as usize * sweep.course.points.len().max(1)],
    };
    lay(river, &river.surface(), true, sweep, &mut made);
    made
}

/// Lays the rows of `made`: `all` of them, or those whose water `surface`
/// last read anew. Which it laid, in runs.
fn lay(
    river: &River,
    surface: &Surface,
    all: bool,
    sweep: &mut Sweep,
    made: &mut Ribbon,
) -> Vec<Range<usize>> {
    let Sweep {
        course,
        vertices: swept,
        spots,
        ground: beside,
        reaches,
        parts,
        ..
    } = sweep;
    let course = &*course;
    let Ribbon { vertices, flow } = made;
    let top = river.top_speed().max(1.0);
    let depth = deepest(river);
    let mut laid: Vec<Range<usize>> = Vec::new();
    // One pair of queue writes costs about as much as copying 32 rows.
    // Bridge short gaps in the upload only, never in the sampling pass.
    const GAP: usize = 32;
    let mut note = |rows: Range<usize>| match laid.last_mut() {
        Some(last) if rows.start <= last.end + GAP => last.end = last.end.max(rows.end),
        _ => laid.push(rows),
    };
    let ends: Vec<usize> = (reaches.iter().skip(1).map(|r| r.base))
        .chain([vertices.len()])
        .collect();
    for (reach, end) in reaches.iter_mut().zip(ends) {
        let Range {
            start: from,
            end: to,
        } = reach.rows;
        // The rounded head and the row behind a fall are derived from the
        // first full section. Upload them with it, not on their own.
        let first = if from < course.head {
            course.head
        } else {
            from + usize::from(course.station[from].1 == 1.0)
        };
        let stale = |i: usize| all || i >= first && surface.moved(&parts[i].cells);
        let stale: Vec<bool> = (from..to).map(stale).collect();
        if !stale.contains(&true) {
            continue;
        }
        let swept = swept[reach.base..end].as_chunks::<SECTION>().0;
        let spots = spots[reach.base..end].as_chunks_mut::<SECTION>().0;
        let rows = vertices[reach.base..end].as_chunks_mut::<SECTION>().0;
        let beside = beside[reach.base..end].as_chunks::<SECTION>().0;
        for ((i, (row, spots)), beside) in (from..).zip(rows.iter_mut().zip(spots)).zip(beside) {
            if !stale[i - from] {
                continue;
            }
            let mut next = swept[i - from];
            let mut texels = [[0; 4]; ACROSS as usize];
            let old = &mut flow[i * ACROSS as usize..][..ACROSS as usize];
            let parts = &mut parts[i];
            let mut changed = all;
            let mut sampled = [false; SECTION];
            let mut ground = *beside;
            // The water lies on over low ground that higher ground further
            // out holds it in by.
            for k in 1..SECTION / 2 {
                for (k, out) in [(k, k - 1), (SECTION - 1 - k, SECTION - k)] {
                    ground[k] = ground[k].zip(ground[out]).map(|(a, b)| a.max(b));
                }
            }
            // What lies under the ribbon there, dry or wet.
            let mut bed = *beside;
            // At a lip it runs to, it draws down onto the water that leaves.
            let lip = course.ends_at_lip(i, to);
            for (k, (vertex, spot)) in next.iter_mut().zip(spots.iter_mut()).enumerate() {
                if !all
                    && let Some(bottom) = parts.wet_bed[k]
                    && !surface.moved(&parts.cells[parts.ends[k - 1]..parts.ends[k]])
                {
                    sampled[k] = true;
                    bed[k] = Some(bottom);
                    *vertex = row[k];
                    texels[k - 1] = old[k - 1];
                    continue;
                }
                let water = spot.as_ref().map(|spot| surface.at(river, &spot.at));
                parts.wet_bed[k] = None;
                // A bank is dry from the course's own level up: what stands
                // higher lies on over it, as where it has met none.
                let low = water.filter(|w| w.dry.is_some_and(|bed| bed <= w.level));
                ground[k] = ground[k].or_else(|| low?.dry);
                bed[k] = bed[k].or_else(|| Some(water?.dry.unwrap_or(water?.level - water?.depth)));
                if let Some((water, spot)) =
                    water.filter(|water| water.dry.is_none()).zip(spot.as_mut())
                {
                    sampled[k] = true;
                    parts.wet_bed[k] = bed[k];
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
                        changed = true;
                    }
                    let [before, after] = spot.beside.as_ref().map_or([None; 2], |(_, beside)| {
                        beside.each_ref().map(|place| {
                            let place = place.as_ref()?;
                            let water = surface.at(river, place);
                            water.dry.is_none().then_some(water.level)
                        })
                    });
                    // Where the water begins there is only what lies ahead.
                    let grade = after.map(|after| match before {
                        Some(before) => (after - before) / (2. * run),
                        None => (after - water.level) / run,
                    });
                    if let Some(grade) = grade {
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
                    texels[k - 1] =
                        [v.x, v.y, white, water.depth / depth].map(og_core::half::f32_to_f16);
                } else if let Some(ground) = ground[k].or_else(|| water?.dry) {
                    vertex.position[1] = ground - SKIRT_DEPTH;
                }
            }
            if changed {
                parts.cells.clear();
                for (spot, end) in spots.iter().zip(&mut parts.ends) {
                    if let Some(spot) = spot {
                        surface.parts(&spot.at, &mut parts.cells);
                        if let Some((_, probes)) = &spot.beside {
                            for probe in probes.iter().flatten() {
                                surface.parts(probe, &mut parts.cells);
                            }
                        }
                    }
                    *end = parts.cells.len();
                }
            }
            extend_banks(&mut next, &sampled, &bed, &ground, lip);
            let start = if i == first { from } else { i };
            if start == i && !all && *row == next && old == texels {
                continue;
            }
            note(start..i + 1);
            *row = next;
            old.copy_from_slice(&texels);
            if i == course.head {
                reach.met = [1, SECTION - 2].map(|k| meets(row[k].position[1], bed[k]));
            }
        }
        // Behind its first point the river stands as high as in the deepest of
        // the water there, still, to the round end of its channel, where it
        // ends as at its first banks and over the ground that lies there.
        if from < course.head {
            let (head, rest) = vertices[reach.base..].split_at_mut(HEAD * SECTION);
            let across = ACROSS as usize;
            let middle = (0..across)
                .max_by(|&a, &b| {
                    let [a, b] =
                        [a, b].map(|j| og_core::half::f16_to_f32(flow[HEAD * across + j][3]));
                    a.total_cmp(&b)
                })
                .map_or(SECTION / 2, |j| j + 1);
            let level = rest[middle].position[1];
            let start = course.points[from + HEAD].xz();
            let width = course.at(river.widths(), from);
            for (k, row) in head.as_chunks_mut::<SECTION>().0.iter_mut().enumerate() {
                let rim = [(0, reach.met[0]), (SECTION - 1, reach.met[1])]
                    .map(|(j, met)| sinks(level, beside[k][j], met).0);
                for (j, v) in row.iter_mut().enumerate() {
                    let out = Vec3::from(v.position).xz().distance(start) / width;
                    let under = rim[0] + (rim[1] - rim[0]) * j as f32 / (SECTION - 1) as f32;
                    v.position[1] = level - under * ((out - 0.5) / (SKIRT - 0.5)).max(0.0);
                    v.normal = [0.0, 1.0, 0.0];
                }
                let out = SKIRT * head_row(k).0;
                let shoals = (1.0 - (2.0 * out).powi(2)).max(0.0);
                for j in 0..across {
                    let depth = og_core::half::f16_to_f32(flow[HEAD * across + j][3]);
                    flow[k * across + j] =
                        [0.0, 0.0, 0.0, depth * shoals].map(og_core::half::f32_to_f16);
                }
            }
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
    laid
}

/// How far water at `level` has met the bank by where its section ends, over
/// the `bed` there: 1 where it has none left, 0 where it still stands deep.
fn meets(level: f32, bed: Option<f32>) -> f32 {
    let depth = bed.map_or(0.0, |bed| level - bed);
    1.0 - ((depth - UNMET[0]) / (UNMET[1] - UNMET[0])).clamp(0.0, 1.0)
}

/// How far below water at `level` the ribbon goes over the `ground` beside
/// it, a skirt's depth of it by the share `met` of the bank, and how much of
/// that is down to lower ground (0..1). Ground a hair under the water's level
/// is where it ends: the ribbon meets it there. It goes a skirt under what
/// lies a skirt lower.
fn sinks(level: f32, ground: Option<f32>, met: f32) -> (f32, f32) {
    let lower = ground.map_or(0.0, |ground| (level - ground).max(0.0));
    let falls = (lower / SKIRT_DEPTH).min(1.0);
    (lower * falls + SKIRT_DEPTH * falls.max(met), falls)
}

// The sweep can extend past the hydraulic section on a bend, and past the
// water where the bed stands out of it. Carry the nearest solved level on,
// into the rock that rises there and to the skirt, instead of climbing back
// to the authored level. Where the ground falls away below it, as to a lower
// reach beside a pool, the ribbon goes under that, and at a `lip`, whose rock
// ends in the open, under both. Where the water still stands deep over the
// `bed` at the end of its section, solved there or carried on over a low
// bank, it runs on level, until the ground there rises through it.
// Keep the current zero outside the section and never bridge a dry row.
fn extend_banks(
    row: &mut [Vertex],
    sampled: &[bool],
    bed: &[Option<f32>],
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
        let met = match k {
            _ if lip => 1.0,
            0 => meets(level, bed[1]),
            k if k == last => meets(level, bed[last - 1]),
            _ => 0.0,
        };
        let (under, falls) = sinks(level, ground[k], met);
        row[k].position[1] = level - under;
        // Down to lower ground it faces the way it goes, not up.
        let [a, b] = [edge, k].map(|k| Vec3::from(row[k].position));
        let out = (b - a).with_y(0.0);
        let lower = ground[k].map_or(0.0, |ground| (level - ground).max(0.0));
        let slope = out * (falls * (lower + SKIRT_DEPTH) / out.length_squared().max(1e-6));
        let normal = Vec3::from(row[edge].normal);
        row[k].normal = (normal + slope * normal.y).normalize().to_array();
    }
}

/// A river's ribbon and flow map as laid, with nothing of the GPU's: a
/// browser's buffers stay on the thread that made them, and rivers are laid
/// side by side.
pub(crate) struct Laying {
    course: Arc<River>,
    sweep: Sweep,
    /// The water it was made from, and what was made.
    surface: Surface,
    made: Ribbon,
    /// The rows yet to be uploaded.
    laid: Vec<Range<usize>>,
}

/// A river's ribbon and flow map on the GPU, made once for its course.
pub(crate) struct RiverMesh {
    pub laying: Laying,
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

impl Laying {
    /// Whether this is `course`'s ribbon.
    pub fn fits(&self, course: &Arc<River>) -> bool {
        Arc::ptr_eq(&self.course, course) || self.course.same_course(course)
    }

    /// A tick changes the stage and current, never the sweep's topology, and
    /// those only where the water has moved as far as `eye` can see, which sees
    /// all there is from `near` metres.
    pub fn follow(&mut self, course: &Arc<River>, eye: Vec3, near: f32) {
        if Arc::ptr_eq(&self.course, course) {
            return;
        }
        self.course = course.clone();
        if self.surface.follow(course, eye, near) {
            self.laid = lay(
                course,
                &self.surface,
                false,
                &mut self.sweep,
                &mut self.made,
            );
        }
    }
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
        let made = ribbon(&course, &mut sweep);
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
            bytemuck::cast_slice(&made.flow),
        );
        RiverMesh {
            top_speed: course.top_speed().max(1.0),
            deepest: deepest(&course),
            vertices: buffer(
                bytemuck::cast_slice(&made.vertices),
                wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            ),
            indices: buffer(
                bytemuck::cast_slice(&sweep.indices),
                wgpu::BufferUsages::INDEX,
            ),
            count: sweep.indices.len() as u32,
            flow: texture.create_view(&Default::default()),
            flow_size: [ACROSS, rows],
            laying: Laying {
                surface: course.surface(),
                made,
                laid: Vec::new(),
                sweep,
                course,
            },
            lips,
        }
    }

    /// Whether this is `course`'s ribbon.
    pub fn fits(&self, course: &Arc<River>) -> bool {
        self.laying.fits(course)
    }

    /// Uploads what [`Laying::follow`] laid.
    pub fn upload(&mut self, queue: &wgpu::Queue) {
        const VERTICES: usize = SECTION * std::mem::size_of::<Vertex>();
        const TEXELS: usize = ACROSS as usize * std::mem::size_of::<[u16; 4]>();
        let texture = self.flow.texture();
        let Laying { made, laid, .. } = &mut self.laying;
        for rows in laid.drain(..) {
            let vertices: &[u8] = bytemuck::cast_slice(&made.vertices);
            let (from, to) = (rows.start * VERTICES, rows.end * VERTICES);
            crate::traffic::write_buffer(queue, &self.vertices, from as u64, &vertices[from..to]);
            let flow: &[u8] = bytemuck::cast_slice(&made.flow);
            crate::traffic::write_texture(
                queue,
                wgpu::TexelCopyTextureInfo {
                    origin: wgpu::Origin3d {
                        y: rows.start as u32,
                        ..Default::default()
                    },
                    ..texture.as_image_copy()
                },
                &flow[rows.start * TEXELS..rows.end * TEXELS],
                wgpu::TexelCopyBufferLayout {
                    bytes_per_row: Some(TEXELS as u32),
                    ..Default::default()
                },
                wgpu::Extent3d {
                    height: rows.len() as u32,
                    ..texture.size()
                },
            );
        }
    }
}
