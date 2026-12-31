//! The shore as the renderer draws it: a sea's seabed texture (the form map
//! the surface and the clipmap's fill shoal the waves by, the foam field's
//! surf), and the shores the water wets (`FrameUniform::shores` and
//! `FrameUniform::shore_mask`, weather_surface.wgsl `shore_wetness`).
//!
//! What stands above a body's rest level by less than its shore's wet
//! height is wet: darkened as its pores fill, and under the swash's film
//! (the lower part, up to the height the waves run up) glossy too. Over a
//! seabed the wet height is the trains' swash's, Hunt's run-up over the
//! beach's own slope there (`og_env::shore::ShoreTrains::run_up`): the
//! film to the run-up of the waves' groups at their mean, the damp sand to
//! twice it, where the higher swashes of the last minutes reached and the
//! sand is draining. The mask over the seabed carries the slope of each beach
//! and keeps the basins inland of the sea's own water dry. Without a
//! seabed (a sea's rocks, a lake's banks) the water laps its shore by half
//! its significant height, a still pond's by its meniscus' few centimetres,
//! within the body's rectangle. The frame wets the [`SHORES`] bodies nearest
//! the eye. A river's surface slopes with its course, so its banks are wet
//! reach by reach ([`river_shores`], `FrameUniform::river_shores`): what
//! stands by a reach's water and above its level there by less than the
//! reach's wet height.

use super::body::{WaterBody, WaterForm, WaterShore};
use glam::{Vec2, Vec3, Vec3Swizzles, Vec4Swizzles};
use og_env::ocean::{Ocean, Shore, ShoreTrains};
use og_env::river::River;
use std::sync::{Arc, Mutex, OnceLock, Weak};

/// The seabed of `body`, a sea with one.
pub(super) fn sea_shore(body: &WaterBody) -> Option<&WaterShore> {
    match &body.form {
        WaterForm::Sea(s) => s.shore.as_ref(),
        _ => None,
    }
}

/// The seabed's texture: per sample its depth, distance, the distance's
/// gradient ([`pack_gradient`]), the beach's slope and the trains' reach
/// ([`pack_beach`]), rgba32float (read with textureLoad and filtered in water_waves.wgsl `shore_between`, as
/// `Shore::sample` filters them, so both read the same).
pub(super) fn shore_texture(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    field: &og_env::ocean::Shore,
) -> wgpu::TextureView {
    let size = wgpu::Extent3d {
        width: field.columns.max(1),
        height: field.rows.max(1),
        depth_or_array_layers: 1,
    };
    let t = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("water shore"),
        size,
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba32Float,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    if field.columns * field.rows > 0 {
        let texels: Vec<[f32; 4]> = (field.texels.iter())
            .zip(field.slopes.iter().zip(&field.reaches))
            .map(|(v, (&slope, &reach))| {
                [v.x, v.y, pack_gradient(v.zw()), pack_beach(slope, reach)]
            })
            .collect();
        crate::traffic::write_texture(
            queue,
            t.as_image_copy(),
            bytemuck::cast_slice(&texels),
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(field.columns * 16),
                rows_per_image: None,
            },
            size,
        );
    }
    t.create_view(&Default::default())
}

/// A gradient, each of its parts within ±1 to 1/2047, as one whole number a
/// float holds exactly (water_waves.wgsl `shore_gradient`).
fn pack_gradient(g: Vec2) -> f32 {
    let of = |v: f32| ((v.clamp(-1.0, 1.0) + 1.0) * 2047.0).round();
    of(g.x) + 4096.0 * of(g.y)
}

/// A beach's slope (0 to 1) and the trains' reach (m, to
/// [`og_env::shore::REACH_MOST`]), each to 1/4095 of its most, as one whole
/// number a float holds exactly (water_waves.wgsl `shore_beach`).
fn pack_beach(slope: f32, reach: f32) -> f32 {
    let of = |v: f32| (v.clamp(0.0, 1.0) * 4095.0).round();
    of(slope) + 4096.0 * of(reach / og_env::shore::REACH_MOST)
}

use crate::frame::{RIVER_SHORES, SHORES};

/// How a shore entry is gated: by the seabed sea's mask, or by its
/// rectangle alone (weather_surface.wgsl `shore_wetness`).
const GATE_MASK: f32 = 1.0;
const GATE_RECT: f32 = 2.0;

/// The damp sand's height over the swash's film's ([`shores`]).
const DAMP_OVER_FILM: f32 = 2.0;

/// A still body's meniscus and lap (m): the least wet height of a shore.
const LAP: f32 = 0.03;

/// How far up what a lake's ground draws up of it (`LakeForm::seep`) still
/// lies on it as a film.
const SEEP_FILM: f32 = 0.1;

/// Side resolution of the seabed sea's mask (`FrameUniform::shore_mask`:
/// 64 × 64 × 16 bits).
const MASK_RES: usize = 64;
/// Its rows of the uniform.
const MASK_ROWS: usize = MASK_RES * MASK_RES / 8;

/// The seabed sea whose shore the mask holds: the first with a seabed.
fn masked_sea(bodies: &[WaterBody]) -> Option<(usize, &WaterShore)> {
    bodies
        .iter()
        .enumerate()
        .find_map(|(i, b)| Some((i, sea_shore(b)?)))
}

/// The shores the frame wets (`FrameUniform::shores`): for each of the
/// [`SHORES`] bodies nearest `eye` (frame) but rivers, its rest level, its
/// wet height over it (with what is still wet from when it stood higher), its
/// film's and its gate, then its xz rectangle (the
/// seabed's for the masked sea). Zero rows past them.
pub(crate) fn shores(
    bodies: &[WaterBody],
    wind: Option<&crate::Wind>,
    eye: Vec3,
) -> [[f32; 4]; 2 * SHORES] {
    let masked = masked_sea(bodies);
    let mut found: Vec<(f32, [[f32; 4]; 2])> = bodies
        .iter()
        .enumerate()
        .filter(|(_, b)| !matches!(b.form, WaterForm::River(_)))
        .map(|(i, b)| {
            let (_, at, mut lo, mut hi) = super::extent::surface(b);
            // What the ground draws up glosses the lowest of it alone.
            let seep = match &b.form {
                WaterForm::Lake(l) => l.seep,
                _ => 0.0,
            };
            let (gate, film) = match masked {
                Some((m, s)) if m == i => {
                    (lo, hi) = seabed_rect(s);
                    (GATE_MASK, sea_mask(s, b.soaked).film)
                }
                _ => {
                    let h = super::waves::significant_height(b, wind);
                    (GATE_RECT, 0.5 * (LAP + 0.5 * h) + SEEP_FILM * seep)
                }
            };
            let p = Vec2::new(eye.x, eye.z);
            let off = (p.clamp(lo, hi) - p).length();
            (
                off,
                [
                    [
                        at.y,
                        film * DAMP_OVER_FILM
                            + b.soaked
                            + (1.0 - SEEP_FILM * DAMP_OVER_FILM) * seep,
                        film,
                        gate,
                    ],
                    [lo.x, lo.y, hi.x, hi.y],
                ],
            )
        })
        .collect();
    found.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut rows = [[0.0; 4]; 2 * SHORES];
    for (k, (_, e)) in found.into_iter().take(SHORES).enumerate() {
        rows[2 * k] = e[0];
        rows[2 * k + 1] = e[1];
    }
    rows
}

/// The share of a stream's velocity head its surface stands up by against
/// what it meets.
const HEAD_SHARE: f32 = 0.2;

/// How far a course's points may stand off a reach's straight line (m):
/// a course has a point every metre or so, and a reach is as many of them
/// as run straight within this.
const REACH_BEND: f32 = 0.1;

/// How high a stream of `speed` (m/s) stands up against what it meets (m).
fn run_up(speed: f32) -> f32 {
    HEAD_SHARE * speed * speed / (2.0 * 9.81)
}

/// A reach of a river's course as the frame carries it ([`river_shores`]).
type Reach = [[f32; 4]; 3];

/// `course`'s reaches, down it: a reach is the water along as many of its
/// points as run in one line (off it by no more than [`REACH_BEND`], their
/// level by no more than a quarter of their film) and wet their banks
/// alike; a fall's drop is not one, but the pool it lands in lies on behind
/// its foot to under its lip, as the ribbon's does (`super::river`). Their
/// ends stand at the solved water, the level the ribbon is drawn at.
fn reaches_of(course: &River) -> Vec<Reach> {
    let (points, widths) = (course.points(), course.widths());
    let (speeds, depths) = (course.speeds(), course.depths());
    let lips: Vec<usize> = course.falls().iter().map(|f| f.point).collect();
    let wet: Vec<_> = (0..points.len()).map(|i| course.soaked(i)).collect();
    // How far the points between `a` and `b` stand off the line between
    // the two: across it (m), and in level (m).
    let off = |a: usize, b: usize| {
        let ab = points[b] - points[a];
        let line = ab.xz().normalize_or_zero();
        let length = ab.xz().length().max(1e-6);
        points[a + 1..b].iter().fold((0.0f32, 0.0f32), |worst, p| {
            let d = *p - points[a];
            let run = d.xz().dot(line);
            (
                worst.0.max((d.xz() - line * run).length()),
                worst.1.max((d.y - ab.y * run / length).abs()),
            )
        })
    };
    // The water's level at point `i`, in segment `seg` beside it.
    let level = |i: usize, seg: usize| {
        course
            .on_reach(points[i].xz(), seg..seg + 1)
            .filter(|water| water.dry.is_none())
            .map_or(points[i].y, |water| water.level)
    };
    let mut found = Vec::new();
    let mut a = 0;
    while a + 1 < points.len() {
        if lips.contains(&a) {
            let (lip, foot) = (points[a], points[a + 1]);
            if a + 2 < points.len() && !lips.contains(&(a + 1)) {
                let still = level(a + 1, a + 1);
                let head = run_up(speeds[a + 1]);
                found.push([
                    [lip.x, lip.z, foot.x, foot.z],
                    [still, still, 0.5 * widths[a + 1], head],
                    [depths[a + 1], 0.0, wet[a + 1], 0.0],
                ]);
            }
            a += 1;
            continue;
        }
        let film = LAP + run_up(speeds[a]);
        let mut b = a + 1;
        while b + 1 < points.len() && !lips.contains(&b) {
            let alike = (wet[b + 1] - wet[a]).abs() <= 0.25 * film
                && (LAP + run_up(speeds[b + 1]) - film).abs() <= 0.25 * film
                && (widths[b + 1] - widths[a]).abs() <= REACH_BEND;
            let (across, bend) = off(a, b + 1);
            if !alike || across > REACH_BEND || bend > 0.25 * film {
                break;
            }
            b += 1;
        }
        let over = |of: &[f32]| of[a..=b].iter().copied().fold(0.0, f32::max);
        let (from, to) = (points[a], points[b]);
        found.push([
            [from.x, from.z, to.x, to.z],
            [
                level(a, a),
                level(b, b - 1),
                0.5 * over(widths) + off(a, b).0,
                run_up(over(speeds)),
            ],
            [over(depths), f32::from(lips.contains(&b)), over(&wet), 0.0],
        ]);
        a = b;
    }
    found
}

/// [`reaches_of`] for `course`, kept while it lives.
fn reaches(course: &Arc<River>) -> Arc<[Reach]> {
    type Entry = (Weak<River>, Arc<[Reach]>);
    static CACHE: OnceLock<Mutex<Vec<Entry>>> = OnceLock::new();
    let cache = CACHE.get_or_init(|| Mutex::new(Vec::new()));
    if let Ok(mut held) = cache.lock() {
        held.retain(|(w, _)| w.strong_count() > 0);
        if let Some((_, r)) = held
            .iter()
            .find(|(w, _)| w.upgrade().is_some_and(|c| Arc::ptr_eq(&c, course)))
        {
            return r.clone();
        }
    }
    let made: Arc<[Reach]> = reaches_of(course).into();
    if let Ok(mut held) = cache.lock() {
        if held.len() >= 16 {
            held.remove(0);
        }
        held.push((Arc::downgrade(course), made.clone()));
    }
    made
}

/// The rivers' banks the frame wets (`FrameUniform::river_shores`): the
/// [`RIVER_SHORES`] reaches of the rivers' courses ([`reaches_of`]) nearest
/// `eye` (frame). Three rows each: where it starts and ends (xz); the
/// water's level at both, half its width (with what its points stand off
/// its line) and how high its middle runs up what stands in it
/// ([`run_up`], less to the banks as the current is); the water's depth,
/// whether it ends at a fall's lip (1), how high over it the banks are still
/// wet from when it stood higher, and how far from the eye the nearest reach
/// left out is (0: none is), before which the wet fades out. Zero rows past
/// them.
pub(crate) fn river_shores(bodies: &[WaterBody], eye: Vec3) -> [[f32; 4]; 3 * RIVER_SHORES] {
    let mut found: Vec<(f32, Reach)> = Vec::new();
    let courses: Vec<_> = bodies
        .iter()
        .filter_map(|body| match &body.form {
            WaterForm::River(river) => Some(&river.course),
            _ => None,
        })
        .collect();
    // Keep course order for equal distances, even when the banks are read in parallel.
    for bank in og_lanes::map(og_lanes::Site::Water, &courses, 1, |course| reaches(course)) {
        for reach in bank.iter() {
            let from = Vec3::new(reach[0][0], reach[1][0], reach[0][1]);
            let ab = Vec3::new(reach[0][2], reach[1][1], reach[0][3]) - from;
            let t = ((eye - from).dot(ab) / ab.length_squared().max(1e-12)).clamp(0.0, 1.0);
            found.push(((from + ab * t).distance(eye), *reach));
        }
    }
    found.sort_by(|a, b| a.0.total_cmp(&b.0));
    let left_out = found.get(RIVER_SHORES).map_or(0.0, |(d, _)| *d);
    let mut rows = [[0.0; 4]; 3 * RIVER_SHORES];
    for (k, (_, e)) in found.into_iter().take(RIVER_SHORES).enumerate() {
        rows[3 * k..3 * k + 3].copy_from_slice(&e);
        rows[3 * k + 2][3] = left_out;
    }
    rows
}

/// The seabed's xz rectangle in the frame.
fn seabed_rect(s: &WaterShore) -> (Vec2, Vec2) {
    let hi = s.origin
        + Vec2::new(
            (s.field.columns.max(1) - 1) as f32,
            (s.field.rows.max(1) - 1) as f32,
        ) * s.field.cell;
    (s.origin, hi)
}

/// The seabed sea's mask, zero without one: the square roots of its beaches'
/// slopes and how much of its swash rises there (`FrameUniform::shore_mask`).
pub(crate) fn shore_mask(bodies: &[WaterBody]) -> [[u32; 4]; MASK_ROWS] {
    masked_sea(bodies).map_or([[0; 4]; MASK_ROWS], |(i, s)| {
        sea_mask(s, bodies[i].soaked).packed
    })
}

/// The masked sea's shore trains at `seconds` (`FrameUniform::shore_trains`),
/// their phase the surface's own (waves/block.rs).
pub(crate) fn shore_trains(bodies: &[WaterBody], seconds: f64) -> [f32; 4] {
    masked_sea(bodies).map_or([0.0; 4], |(_, s)| {
        let t = &s.trains;
        [t.k, t.amplitude, Ocean::train_phase(t, seconds), 0.0]
    })
}

/// A seabed sea's wet shore: the mask and the swash's highest film (m).
#[derive(Clone, Copy)]
struct SeaMask {
    packed: [[u32; 4]; MASK_ROWS],
    film: f32,
}

/// The step (m) [`sea_mask`] takes what a sea has left wet in, so that it is
/// not made again each frame the shore dries.
const SOAKED_STEP: f32 = 0.1;

/// [`sea_mask_of`] for `s`, kept while its seabed lives, its trains are the
/// same and it leaves its shore wet as high.
fn sea_mask(s: &WaterShore, soaked: f32) -> SeaMask {
    type Entry = (Weak<Shore>, (ShoreTrains, f32), SeaMask);
    let soaked = (soaked / SOAKED_STEP).ceil() * SOAKED_STEP;
    static CACHE: OnceLock<Mutex<Vec<Entry>>> = OnceLock::new();
    let cache = CACHE.get_or_init(|| Mutex::new(Vec::new()));
    if let Ok(mut held) = cache.lock() {
        held.retain(|(w, _, _)| w.strong_count() > 0);
        if let Some((_, _, m)) = held.iter().find(|(w, of, _)| {
            *of == (s.trains, soaked) && w.upgrade().is_some_and(|f| Arc::ptr_eq(&f, &s.field))
        }) {
            return *m;
        }
    }
    let m = sea_mask_of(&s.field, &s.trains, soaked);
    if let Ok(mut held) = cache.lock() {
        if held.len() >= 4 {
            held.remove(0);
        }
        held.push((Arc::downgrade(&s.field), (s.trains, soaked), m));
    }
    m
}

/// The seabed `field`'s wet shore under `trains`: over a 64 × 64 grid on
/// it, the slope of each cell's beach (what og_env runs the swash up) and how
/// much of the swash rises there at their mean group; the
/// cells inland of the water connected to the grid's edge (the sea's own)
/// none, fading over the distance the wet can reach at the gentlest slope:
/// the damp sand's, and that of the `soaked` metres over its level the sea
/// stood at.
fn sea_mask_of(field: &Shore, trains: &ShoreTrains, soaked: f32) -> SeaMask {
    const N: usize = MASK_RES;
    let (cols, rows) = (field.columns as usize, field.rows as usize);
    let none = SeaMask {
        packed: [[0; 4]; MASK_ROWS],
        film: 0.0,
    };
    let height = 2.0 * trains.amplitude;
    if cols < 2 || rows < 2 || field.texels.len() < cols * rows || height + soaked <= 0.0 {
        return none;
    }
    let cell_of =
        |c: usize, r: usize| ((r * N) / rows).min(N - 1) * N + ((c * N) / cols).min(N - 1);
    // Per cell: is any sample wet.
    let mut wet = [false; N * N];
    for r in 0..rows {
        for c in 0..cols {
            if field.texels[r * cols + c].x > 0.0 {
                wet[cell_of(c, r)] = true;
            }
        }
    }
    // The sea's own water: the wet cells connected to the grid's edge (all
    // of them for a landlocked body that touches no edge).
    let mut sea = [false; N * N];
    let mut queue = std::collections::VecDeque::new();
    for g in 0..N {
        for (x, z) in [(g, 0), (g, N - 1), (0, g), (N - 1, g)] {
            let k = z * N + x;
            if wet[k] && !sea[k] {
                sea[k] = true;
                queue.push_back((x, z));
            }
        }
    }
    if queue.is_empty() {
        sea = wet;
    }
    while let Some((x, z)) = queue.pop_front() {
        for (dx, dz) in [(-1isize, 0isize), (1, 0), (0, -1), (0, 1)] {
            let (nx, nz) = (x as isize + dx, z as isize + dz);
            if (0..N as isize).contains(&nx) && (0..N as isize).contains(&nz) {
                let k = nz as usize * N + nx as usize;
                if wet[k] && !sea[k] {
                    sea[k] = true;
                    queue.push_back((nx as usize, nz as usize));
                }
            }
        }
    }
    // Each cell's beach, and its distance (m) from the sea's water.
    let step = Vec2::new(
        (cols - 1) as f32 * field.cell / (N - 1) as f32,
        (rows - 1) as f32 * field.cell / (N - 1) as f32,
    );
    let beach: [(f32, f32); N * N] = std::array::from_fn(|k| {
        let at = field.origin + Vec2::new((k % N) as f32, (k / N) as f32) * step;
        let at = field.sample(at);
        at.map_or((0.0, 0.0), |sp| {
            // As Ocean::shoaling: lower where two shores meet and at the
            // seabed's edge, and fading seaward.
            let here = height * sp.coherence * sp.inside;
            let whole = trains.run_up(height, sp.slope).max(1e-6);
            let fade = 1.0 - smoothstep(0.0, here.max(1e-6), sp.slope * sp.distance);
            (sp.slope, trains.run_up(here, sp.slope) / whole * fade)
        })
    });
    let mut dist = sea.map(|sea| if sea { 0.0 } else { f32::INFINITY });
    chamfer(&mut dist, step);
    let steepest = beach.iter().map(|b| b.0).fold(0.0f32, f32::max);
    let highest = trains.run_up(height, steepest);
    if highest + soaked <= 0.0 {
        return none;
    }
    // The damp sand reaches twice the film up the gentlest slope, over what
    // the sea has left.
    let reach = ((DAMP_OVER_FILM * highest + soaked) / 0.02)
        .clamp(4.0, 100.0)
        .max(2.5 * step.max_element());
    let mut packed = [[0u32; 4]; MASK_ROWS];
    for k in 0..N * N {
        let reached = 1.0 - smoothstep(0.6 * reach, reach, dist[k]);
        let root = (beach[k].0 * reached).clamp(0.0, 1.0).sqrt();
        let byte = |v: f32| (v * 255.0).round() as u32;
        let texel = byte(root) | byte(beach[k].1) << 8;
        packed[k >> 3][(k >> 1) & 3] |= texel << ((k & 1) * 16);
    }
    SeaMask {
        packed,
        film: highest,
    }
}

/// Two-pass 8-connected chamfer distances from the zeros of `dist`, over a
/// 64 × 64 grid of cells `step` metres apart.
fn chamfer(dist: &mut [f32], step: Vec2) {
    const N: usize = MASK_RES;
    let diagonal = step.length();
    let mut pass = |order: &mut dyn Iterator<Item = usize>, s: isize| {
        for k in order {
            let (x, z) = ((k % N) as isize, (k / N) as isize);
            for (dx, dz, d) in [
                (s, 0, step.x),
                (0, s, step.y),
                (s, s, diagonal),
                (-s, s, diagonal),
            ] {
                let (nx, nz) = (x + dx, z + dz);
                if (0..N as isize).contains(&nx) && (0..N as isize).contains(&nz) {
                    dist[k] = dist[k].min(dist[nz as usize * N + nx as usize] + d);
                }
            }
        }
    };
    pass(&mut (0..N * N), -1);
    pass(&mut (0..N * N).rev(), 1);
}

use og_core::math::smoothstep;

/// A river's banks are wet reach by reach, the reach by the eye first, and
/// not down its falls.
#[test]
fn a_rivers_banks_are_wet_by_its_reaches_and_not_down_its_falls() {
    // 40 m at 12 m, a fall, 40 m at the foot's level; 4 m wide.
    let course = og_env::river::River::new(
        &[
            Vec3::new(0.0, 12.0, -70.0),
            Vec3::new(0.0, 12.0, -30.0),
            Vec3::new(0.0, 0.0, -29.8),
            Vec3::new(0.0, 0.0, 10.0),
        ],
        4.0,
        1.5,
    )
    .unwrap();
    let body = WaterBody {
        form: WaterForm::River(super::body::RiverForm {
            course: Arc::new(course),
            mist: 0.0,
            fluids: Vec::new(),
            air: Vec::new(),
        }),
        ..WaterBody::default()
    };
    let rows = river_shores(&[body], Vec3::new(6.0, 2.0, -20.0));
    // The reach below the fall, its pool on to under the lip, then the
    // reach above it; no fourth.
    assert_eq!(rows[0], [0.0, -29.8, 0.0, 10.0]);
    assert_eq!(rows[1][..3], [0.0, 0.0, 2.0]);
    assert_eq!(rows[3], [0.0, -30.0, 0.0, -29.8]);
    assert_eq!(rows[4][..3], [0.0, 0.0, 2.0]);
    assert_eq!(rows[6], [0.0, -70.0, 0.0, -30.0]);
    // At the solved water, a little drawn down by the lip.
    assert!((rows[7][0] - 12.0).abs() < 0.01 && (rows[7][1] - 12.0).abs() < 0.01);
    assert_eq!(rows[7][2], 2.0);
    assert_eq!(rows[10][2], 0.0);
    // What stands in the stream is wet higher than its bank.
    assert!(rows[1][3] > 0.0);
    // Only the reach above the fall ends at a lip.
    assert_eq!([rows[2][1], rows[5][1], rows[8][1]], [0.0, 0.0, 1.0]);
}

/// A course has a point every metre, as the runtime samples a path: its
/// banks are wet down its whole length wherever the eye is, round a bend
/// too, and not for the few metres by the eye.
#[test]
fn a_rivers_banks_are_wet_down_its_whole_course() {
    // 35 m at 12 m, a fall, 50 m straight at the foot's level, then 30 m
    // round a turn of 30 m radius; 5 m wide.
    let mut points: Vec<Vec3> = (0..=35)
        .map(|k| Vec3::new(0.0, 12.0, -65.0 + k as f32))
        .collect();
    points.extend((0..=50).map(|k| Vec3::new(0.0, 0.0, -29.8 + k as f32)));
    points.extend((1..=30).map(|k| {
        let a = k as f32 / 30.0;
        Vec3::new(30.0 * (1.0 - a.cos()), 0.0, 20.2 + 30.0 * a.sin())
    }));
    let course = Arc::new(og_env::river::River::new(&points, 5.0, 1.5).unwrap());
    let on_course: Vec<Vec3> = course.points().to_vec();
    let body = WaterBody {
        form: WaterForm::River(super::body::RiverForm {
            course,
            mist: 0.0,
            fluids: Vec::new(),
            air: Vec::new(),
        }),
        ..WaterBody::default()
    };
    for eye in [
        Vec3::new(3.0, 3.6, -16.0),
        Vec3::new(3.0, 3.6, 18.0),
        Vec3::new(40.0, 30.0, 60.0),
    ] {
        let rows = river_shores(std::slice::from_ref(&body), eye);
        // None is left out, and every point of the course is by a reach's
        // water.
        assert_eq!(rows[2][3], 0.0, "from {eye}");
        for p in &on_course {
            let by = (0..RIVER_SHORES).any(|k| {
                let (ends, water) = (rows[3 * k], rows[3 * k + 1]);
                let (a, b) = (Vec2::new(ends[0], ends[1]), Vec2::new(ends[2], ends[3]));
                let t =
                    ((p.xz() - a).dot(b - a) / (b - a).length_squared().max(1e-12)).clamp(0.0, 1.0);
                let level = water[0] + (water[1] - water[0]) * t;
                water[2] > 0.0
                    && (p.xz() - (a + (b - a) * t)).length() <= REACH_BEND + 1e-3
                    && (p.y - level).abs() < 0.02
            });
            assert!(by, "{p} from {eye}");
        }
    }
}

/// The shore a sea has fallen from is wet as far as it stood, with waves or
/// without; one it never reached is dry.
#[test]
fn a_shore_the_sea_has_left_is_wet_as_far_as_it_stood() {
    // A beach of 0.07, the waterline at z 100 m, land toward -z.
    let (n, cell) = (257u32, 0.5);
    let depth: Vec<f32> = (0..n * n)
        .map(|i| 0.07 * ((i / n) as f32 * cell - 100.0))
        .collect();
    let field = Shore::new(Vec2::ZERO, cell, n, n, &depth).unwrap();
    let slope = |mask: &SeaMask, z: f32| {
        let k = (z / 128.0 * 63.0).round() as usize * MASK_RES + MASK_RES / 2;
        let root = (mask.packed[k >> 3][(k >> 1) & 3] >> ((k & 1) * 16)) & 255;
        let root = root as f32 / 255.0;
        root * root
    };
    let trains = |height: f32| ShoreTrains::new(2.0 * height, 1.0, 40.0);
    for height in [0.0, 0.1] {
        // It stood 0.9 m higher: 12.9 m up the beach.
        let left = sea_mask_of(&field, &trains(height), 0.9);
        // (The shader takes the gentlest beach's hundredth for all of what it left.)
        assert!(slope(&left, 100.0 - 12.9) >= 0.01, "waves of {height} m");
        assert_eq!(slope(&left, 4.0), 0.0, "waves of {height} m");
    }
    assert_eq!(slope(&sea_mask_of(&field, &trains(0.0), 0.0), 100.0), 0.0);
}
