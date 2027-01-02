//! Visual bodies (og-physics' SIMULATION_VISUAL): cloth, soft volumes and
//! garments the renderer simulates on the GPU for looks only, with nothing
//! read back. XPBD in small steps, one workgroup per body; the method is
//! implemented in `shaders/visual_body.wgsl`.
//!
//! The host hands in, each frame, the body's rest shape where its entity
//! is this tick (a cloth's or soft volume's coarse mesh through
//! [`crate::RenderScene::set_simulation_surface`]; a garment's skinned
//! pose is posed on the GPU), and the scene's colliders. The rest shape is
//! three things at once: the rest lengths and volume, the targets of the
//! pinned points (moved between the frame's two over its substeps), and
//! the state a reset starts from. Ticks drive it: a frame steps the ticks
//! since the last one it drew (up to [`crate::fields::MAX_CATCH_UP`]); a world that went
//! back, a new body or a larger jump starts again from the rest shape and
//! simulates [`PREROLL`] ticks before it is drawn, so it appears settled.
//!
//! Bindings: one compute-only layout of five storage buffers (the body's
//! header and topology, the frame's colliders, its state, its
//! self-collision grid and the points it draws into), beside the
//! existing layouts, none of which change.

use crate::surface::SimulationSurface;
use crate::{Deferred, MeshData, SceneCollider};
use glam::{Mat4, Vec3};
use og_core::cloth::{Fabric, Piece, Sheet};
use std::sync::Arc;

pub(crate) const WGSL: &str = wgsl_library!("visual_body.wgsl");
const COLLIDERS: &str = wgsl!("scene_colliders.wgsl");

const SURFACE_OUT: &str = "
struct Vertex { pn: vec4<f32>, nuv: vec4<f32>, color: vec4<f32>, tangent: vec4<f32> }
@group(0) @binding(4) var<storage, read_write> output: array<Vertex>;
fn emit(i: u32, p: vec3<f32>) { output[i].pn = vec4<f32>(p, output[i].pn.w); }
";
const GARMENT_OUT: &str = "
@group(0) @binding(4) var<storage, read_write> output: array<vec4<f32>>;
fn emit(i: u32, p: vec3<f32>) { output[i] = vec4<f32>(p, 1.0); }
";

/// The solver for simulation surfaces (writing their coarse vertices).
pub(crate) fn surface_source() -> String {
    format!("{COLLIDERS}\n{WGSL}{SURFACE_OUT}")
}

/// The solver for garments (writing their posed points).
pub(crate) fn garment_source() -> String {
    format!("{COLLIDERS}\n{WGSL}{GARMENT_OUT}")
}

/// The ticks a body that starts again simulates before it is drawn.
pub const PREROLL: u32 = 60;
/// Neighbours a point keeps for self-collision.
const NEIGHBOURS: u32 = 16;
/// Compliance (m/N, every point of unit mass) of a constraint of
/// stiffness 0.5; 1 is rigid (0), and it grows with ((1 - s) / s)² below.
const COMPLIANCE: f32 = 2e-6;

/// How a simulation surface is simulated on the GPU
/// ([`crate::RenderScene::set_visual_body`]), or a garment
/// ([`crate::GarmentDeformation::visual`]). Rates are per tick, lengths in
/// metres.
#[derive(Clone, Debug, PartialEq)]
pub struct VisualBody {
    /// The points held to their place in the rest shape (cloth pins,
    /// `pinTop`), ascending; a garment's are those of reach 0.
    pub pinned: Arc<[u32]>,
    /// A garment's reach per point: how far it may stray from its skinned
    /// target (0: on it). Empty for a surface.
    pub reach: Arc<[f32]>,
    /// A garment's backstop: how far behind its target along the skin's
    /// normal a point may go, and optional spherical backstop radius (0: planar).
    pub backstop: f32,
    pub backstop_radius: f32,
    /// Small solver steps per tick, each one pass over the constraints.
    pub substeps: u32,
    /// The share of its velocity a point keeps per tick (the component's
    /// `damping`, a rate, through `og_core::math::damping_keep`).
    pub keep: f32,
    /// The acceleration of gravity (og.Physics.gravity times the scale).
    pub gravity: Vec3,
    /// Air velocity in metres per second, its gusting, and aerodynamic coefficients.
    pub wind: Vec3,
    pub gust: f32,
    pub drag: f32,
    pub lift: f32,
    /// Material area/volume density (kg/m² or kg/m³), scaling aerodynamics and buoyancy.
    pub density: f32,
    /// The distance points keep from the scene's colliders (0: none).
    pub radius: f32,
    /// The share of its slide a point touching a collider loses per tick.
    pub friction: f32,
    /// The distance points keep from the body's other points (0: none).
    pub thickness: f32,
    /// What a cloth or a garment is made of (its `density` and `friction`
    /// are the body's own).
    pub fabric: Fabric,
    /// How firmly a soft volume's surface holds its lengths, 0 to 1.
    pub stiffness: f32,
    /// The volume kept as a share of the rest volume, and how firmly (a
    /// soft volume's; 0 for cloth).
    pub pressure: f32,
    pub volume_stiffness: f32,
    /// The 2D profile's plane: points keep this z.
    pub plane: Option<f32>,
    /// A garment's rest shape and skin normals (None for a surface).
    pub garment: Option<VisualGarment>,
}

/// World-space tapered skeleton capsule for visual garment body collision.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct VisualCapsule {
    pub a: Vec3,
    pub b: Vec3,
    pub radius_a: f32,
    pub radius_b: f32,
}

/// A visual garment's shapes this frame, in the world: its welded points'
/// bind shape where the entity is (the rest lengths), the skin's normals at
/// its targets (the backstop's direction), and optional skeleton capsules.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct VisualGarment {
    pub iterations: u32,
    pub teleport_distance: f32,
    pub rest: Arc<Vec<Vec3>>,
    pub normals: Arc<Vec<Vec3>>,
    /// Each point's way along the warp as `rest` lies, and what piece it is of
    /// (either empty: [`Sheet::new`]'s own).
    pub warp: Arc<Vec<Vec3>>,
    pub pieces: Arc<Vec<Piece>>,
    pub capsules: Arc<Vec<VisualCapsule>>,
}

impl Default for VisualBody {
    fn default() -> Self {
        VisualBody {
            pinned: Arc::from([]),
            reach: Arc::from([]),
            backstop: 0.0,
            backstop_radius: 0.0,
            substeps: 16,
            keep: 0.985,
            gravity: Vec3::new(0.0, -9.81, 0.0),
            wind: Vec3::ZERO,
            gust: 0.0,
            drag: 1.0,
            lift: 0.7,
            density: 1.0,
            radius: 0.0,
            friction: 0.0,
            thickness: 0.0,
            fabric: Fabric::named(og_core::cloth::FABRIC_COTTON).expect("a fabric"),
            stiffness: 1.0,
            pressure: 0.0,
            volume_stiffness: 0.0,
            plane: None,
            garment: None,
        }
    }
}

/// What a frame does with a body: start again (from its rest shape, with
/// the preroll), and how many ticks it steps.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Plan {
    pub reset: bool,
    pub steps: u32,
    /// The first tick stepped (the gust's clock).
    pub first: u64,
}

/// The frame's plan for a body last stepped to `last` (`None`: new) at
/// `tick`.
pub(crate) fn plan(last: Option<u64>, tick: u64) -> Plan {
    // The preroll settles the body, so it is as long at the world's first
    // tick as at any other: its clock starts before the tick drawn.
    let steps = crate::fields::catch_up::catch_up(last, tick, 1);
    if steps.restart {
        Plan {
            reset: true,
            steps: PREROLL,
            first: tick.wrapping_sub(u64::from(PREROLL)),
        }
    } else {
        Plan {
            reset: false,
            steps: steps.count as u32,
            first: steps.first,
        }
    }
}

/// The kind word of the header.
fn kind(surface: Option<SimulationSurface>, body: &VisualBody) -> u32 {
    match surface {
        Some(SimulationSurface::Cloth { .. }) => 0,
        Some(SimulationSurface::SoftBody) if body.plane.is_some() => 2,
        Some(SimulationSurface::SoftBody) => 1,
        None => 3,
    }
}

/// What holds a body's points: a soft volume's or a ring's links, each with
/// its length at rest, or a cloth's or a garment's sheet.
fn constraints(
    surface: Option<SimulationSurface>,
    body: &VisualBody,
    rest: &[Vec3],
    triangles: &[[u32; 3]],
) -> (Vec<(u32, u32, f32)>, Sheet) {
    let length = |a: u32, b: u32| rest[a as usize].distance(rest[b as usize]);
    match surface {
        Some(SimulationSurface::SoftBody) if body.plane.is_some() => {
            let n = rest.len() as u32;
            let links = (0..n).map(|i| (i, (i + 1) % n, length(i, (i + 1) % n)));
            (links.collect(), Sheet::default())
        }
        Some(SimulationSurface::SoftBody) => (
            Sheet::new(rest, triangles, &[], &[]).edges,
            Sheet::default(),
        ),
        _ => {
            let (warp, pieces) = (body.garment.as_ref())
                .map_or((&[][..], &[][..]), |g| (&g.warp[..], &g.pieces[..]));
            (Vec::new(), Sheet::new(rest, triangles, warp, pieces))
        }
    }
}

/// Greedy colouring: no two constraints of a colour share a point, so they
/// solve in parallel. By colour, the constraints' indices.
fn colour<const N: usize>(on: &[[u32; N]], points: usize) -> Vec<Vec<u32>> {
    let mut used: Vec<Vec<u64>> = vec![Vec::new(); points];
    let mut out: Vec<Vec<u32>> = Vec::new();
    for (k, ids) in on.iter().enumerate() {
        let mut word = 0;
        let c = loop {
            let taken = ids.iter().fold(0, |m, &p| {
                m | used[p as usize].get(word).copied().unwrap_or(0)
            });
            if taken != u64::MAX {
                break word * 64 + (!taken).trailing_zeros() as usize;
            }
            word += 1;
        };
        for &p in ids {
            let bits = &mut used[p as usize];
            bits.resize(bits.len().max(c / 64 + 1), 0);
            bits[c / 64] |= 1u64 << (c % 64);
        }
        out.resize(out.len().max(c + 1), Vec::new());
        out[c].push(k as u32);
    }
    out
}

/// The kind word of a colour (visual_body.wgsl's LINK, STRAIN and HINGE).
const LINK: u32 = 0;
const STRAIN: u32 = 1;
const HINGE: u32 = 2;

/// The enclosed volume of a closed surface (relative to its first point).
fn volume(rest: &[Vec3], triangles: &[[u32; 3]]) -> f32 {
    let o = rest.first().copied().unwrap_or_default();
    triangles
        .iter()
        .map(|t| {
            let [a, b, c] = t.map(|i| rest[i as usize] - o);
            a.dot(b.cross(c)) / 6.0
        })
        .sum()
}

/// The area of a ring in the xy plane.
fn area(rest: &[Vec3]) -> f32 {
    let n = rest.len();
    (0..n)
        .map(|i| {
            let (a, b) = (rest[i] - rest[0], rest[(i + 1) % n] - rest[0]);
            (a.x * b.y - b.x * a.y) * 0.5
        })
        .sum()
}

/// Header words (visual_body.wgsl's constants).
mod h {
    pub const N: usize = 0;
    pub const KIND: usize = 1;
    pub const COLUMNS: usize = 2;
    pub const ROWS: usize = 3;
    pub const STEPS: usize = 4;
    pub const RESET: usize = 5;
    pub const SUB: usize = 6;
    pub const TICK: usize = 7;
    pub const DT: usize = 8;
    pub const KEEP: usize = 9;
    pub const GRAVITY: usize = 10;
    pub const PLANAR: usize = 13;
    pub const PLANE_Z: usize = 14;
    pub const WIND: usize = 15;
    pub const GUST: usize = 18;
    pub const RADIUS: usize = 19;
    pub const FRICTION: usize = 20;
    pub const THICKNESS: usize = 21;
    pub const ALPHA_STRETCH: usize = 22;
    pub const MAX_STRETCH: usize = 23;
    pub const VOLUME_K: usize = 24;
    pub const PRESSURE: usize = 25;
    pub const REST_VOLUME: usize = 26;
    pub const COLOURS: usize = 27;
    pub const COLOUR_TABLE: usize = 28;
    pub const INV_MASS: usize = 29;
    pub const TETHER: usize = 30;
    pub const TRIANGLES: usize = 31;
    pub const TRIANGLE_COUNT: usize = 32;
    pub const CSR: usize = 33;
    pub const CELLS: usize = 34;
    pub const NEIGHBOURS: usize = 35;
    pub const COLLIDER_LIST: usize = 36;
    pub const REACH: usize = 37;
    pub const BACKSTOP: usize = 38;
    pub const SHEAR: usize = 39;
    pub const WORLD: usize = 40;
    pub const MODEL: usize = 52;
    pub const SHIFT: usize = 64;
    pub const FORCES: usize = 67;
    pub const DRAG: usize = 68;
    pub const LIFT: usize = 69;
    pub const DENSITY: usize = 70;
    pub const BACKSTOP_RADIUS: usize = 71;
    pub const CAPSULES: usize = 72;
    pub const CAPSULE_COUNT: usize = 73;
    pub const WATERS: usize = 74;
    pub const WATER_COUNT: usize = 75;
    pub const OWNER: usize = 76;
    pub const ITERATIONS: usize = 77;
    pub const LAMBDAS: usize = 78;
    pub const STEP_RATIO: usize = 79;
    pub const DRAWN: usize = 80;
    pub const WARP: usize = 81;
    pub const WEFT: usize = 82;
    pub const BEND_WARP: usize = 83;
    pub const BEND_WEFT: usize = 84;
    pub const LEN: usize = 85;
}

/// A body's topology as the GPU reads it, and what decides when to build
/// it again.
#[derive(Debug, PartialEq)]
pub(crate) struct Topology {
    /// Header (its static words filled) and data.
    pub words: Vec<u32>,
    pub points: u32,
    /// Self-collision hash cells (0: none).
    pub cells: u32,
    /// The multipliers its constraints keep through a substep.
    multipliers: u32,
    /// The farthest a point can be from its rest place: the culling margin.
    pub margin: f32,
    key: TopologyKey,
}

#[derive(Debug, PartialEq)]
struct TopologyKey {
    kind: u32,
    points: usize,
    triangles: Vec<[u32; 3]>,
    pinned: Arc<[u32]>,
    reach: Arc<[f32]>,
    thickness: bool,
    /// Every edge's points and rest length: a rest shape whose lengths
    /// moved builds the topology again.
    edges: Vec<(u32, u32, f32)>,
    pieces: Arc<Vec<Piece>>,
    /// Roundoff in lengths formed from world-space rest positions.
    precision: f32,
}

/// What piece each point of a garment is of.
fn pieces(body: &VisualBody) -> Arc<Vec<Piece>> {
    (body.garment.as_ref()).map_or_else(Arc::default, |g| g.pieces.clone())
}

/// A rest length's change that builds the topology again.
const REST_TOLERANCE: f32 = 1e-4;

impl Topology {
    pub(crate) fn build(
        surface: Option<SimulationSurface>,
        body: &VisualBody,
        rest: &[Vec3],
        triangles: &[[u32; 3]],
    ) -> Topology {
        let n = rest.len();
        let kind = kind(surface, body);
        let (links, sheet) = constraints(surface, body, rest, triangles);
        let mut w = vec![0u32; h::LEN];
        w[h::N] = n as u32;
        w[h::KIND] = kind;
        if let Some(SimulationSurface::Cloth { columns, rows }) = surface {
            w[h::COLUMNS] = columns;
            w[h::ROWS] = rows;
        }
        // Each colour's first constraint, how many, their kind and where their
        // multipliers are; then the constraints.
        let (mut table, mut held, mut multipliers) = (Vec::new(), Vec::new(), 0u32);
        let mut lay = |colours: Vec<Vec<u32>>, kind, each, row: &dyn Fn(usize, &mut Vec<u32>)| {
            for members in colours {
                table.push([held.len() as u32, members.len() as u32, kind, multipliers]);
                multipliers += members.len() as u32 * each;
                for k in members {
                    row(k as usize, &mut held);
                }
            }
        };
        let on: Vec<_> = links.iter().map(|&(a, b, _)| [a, b]).collect();
        lay(colour(&on, n), LINK, 1, &|k, out| {
            let (a, b, rest) = links[k];
            out.extend([a, b, rest.to_bits()]);
        });
        let on: Vec<_> = sheet.strains.iter().map(|s| s.points).collect();
        lay(colour(&on, n), STRAIN, 3, &|k, out| {
            let s = &sheet.strains[k];
            out.extend(s.points);
            let rest = s.weft.iter().chain(&s.warp).chain([&s.hold]);
            out.extend(rest.map(|v| v.to_bits()));
        });
        let on: Vec<_> = sheet.hinges.iter().map(|s| s.points).collect();
        lay(colour(&on, n), HINGE, 1, &|k, out| {
            let s = &sheet.hinges[k];
            out.extend(s.points);
            out.extend([s.rest, s.warp, s.weft].map(f32::to_bits));
        });
        w[h::COLOURS] = table.len() as u32;
        w[h::COLOUR_TABLE] = w.len() as u32;
        let base = (w.len() + table.len() * 4) as u32;
        for [first, count, kind, at] in table {
            w.extend([base + first, count, kind, at]);
        }
        w.extend(held);
        let mut inv = if matches!(kind, 0 | 3) {
            og_core::math::inverse_vertex_areas(rest, triangles)
        } else {
            vec![1.0f32; n]
        };
        for &p in body.pinned.iter() {
            if let Some(m) = inv.get_mut(p as usize) {
                *m = 0.0;
            }
        }
        for (m, &r) in inv.iter_mut().zip(body.reach.iter()) {
            if r <= 0.0 {
                *m = 0.0;
            }
        }
        w[h::INV_MASS] = w.len() as u32;
        w.extend(inv.iter().map(|m| m.to_bits()));
        // Long-range attachments to the nearest pin at rest; a garment's by way
        // of its cloth.
        let mut margin = 0.0f32;
        if kind != 3 && !body.pinned.is_empty() {
            w[h::TETHER] = w.len() as u32;
            for (i, p) in rest.iter().enumerate() {
                let nearest = body
                    .pinned
                    .iter()
                    .filter(|&&k| (k as usize) < n)
                    .map(|&k| (k, (rest[k as usize] - *p).length()))
                    .min_by(|a, b| a.1.total_cmp(&b.1));
                match nearest {
                    Some((k, d)) if inv[i] > 0.0 => {
                        w.extend([k, d.to_bits()]);
                        margin = margin.max(2.0 * d);
                    }
                    _ => w.extend([u32::MAX, 0]),
                }
            }
        } else if kind == 3 {
            w[h::TETHER] = w.len() as u32;
            let tethers = og_core::cloth::tethers(&body.reach, &sheet.edges);
            for (i, tether) in tethers.into_iter().enumerate() {
                let (pin, far) = tether.filter(|_| inv[i] > 0.0).unwrap_or((u32::MAX, 0.0));
                w.extend([pin, far.to_bits()]);
            }
            margin = body.reach.iter().fold(0.0, |m, &r| m.max(r));
        } else {
            // Unpinned: nothing holds it near its rest shape.
            margin = 8.0;
        }
        let mut rest_volume = 0.0;
        // The triangles and each point's incident ones: a soft volume's
        // volume, a cloth's and a garment's aerodynamics.
        if kind != 2 && !triangles.is_empty() {
            w[h::TRIANGLES] = w.len() as u32;
            w[h::TRIANGLE_COUNT] = triangles.len() as u32;
            w.extend(triangles.iter().flatten());
            let mut incident = vec![Vec::new(); n];
            for (t, tri) in triangles.iter().enumerate() {
                for &p in tri {
                    incident[p as usize].push(t as u32);
                }
            }
            w[h::CSR] = w.len() as u32;
            let mut end = 0;
            for f in &incident {
                w.push(end);
                end += f.len() as u32;
            }
            w.push(end);
            w.extend(incident.into_iter().flatten());
        }
        if kind == 1 {
            rest_volume = volume(rest, triangles);
        } else if kind == 2 {
            rest_volume = area(rest);
        }
        w[h::REST_VOLUME] = rest_volume.to_bits();
        if kind == 3 {
            w[h::REACH] = w.len() as u32;
            w.extend(body.reach.iter().map(|r| r.max(0.0).to_bits()));
        }
        let cells = if body.thickness > 0.0 {
            (2 * n as u32).max(64).next_power_of_two()
        } else {
            0
        };
        w[h::CELLS] = cells;
        w[h::NEIGHBOURS] = NEIGHBOURS;
        w[h::LAMBDAS] = if cells == 0 {
            0
        } else {
            2 * cells + n as u32 * (2 + NEIGHBOURS)
        };
        Topology {
            words: w,
            points: n as u32,
            cells,
            multipliers,
            margin: margin + body.radius.max(0.0) + body.thickness.max(0.0),
            key: TopologyKey {
                kind,
                points: n,
                triangles: triangles.to_vec(),
                pinned: body.pinned.clone(),
                reach: body.reach.clone(),
                thickness: body.thickness > 0.0,
                edges: if matches!(kind, 1 | 2) {
                    links
                } else {
                    sheet.edges
                },
                pieces: pieces(body),
                precision: rest
                    .iter()
                    .map(|p| p.abs().max_element())
                    .fold(0.0, f32::max)
                    * (2.0 * f32::EPSILON),
            },
        }
    }

    /// Whether `build` from these would give this topology.
    pub(crate) fn matches(
        &self,
        surface: Option<SimulationSurface>,
        body: &VisualBody,
        rest: &[Vec3],
        triangles: &[[u32; 3]],
    ) -> bool {
        let k = &self.key;
        k.kind == kind(surface, body)
            && k.points == rest.len()
            && k.triangles == triangles
            && k.pinned == body.pinned
            // A rotating model's extracted scale can vary by a few ulps.
            // Rebuilding on that noise discards the cloth's live velocities.
            && k.reach.len() == body.reach.len()
            && k.reach.iter().zip(body.reach.iter()).all(|(&a,&b)| (a-b).abs() <= 8. * f32::EPSILON * a.max(b))
            && k.thickness == (body.thickness > 0.0)
            && k.pieces == pieces(body)
            && k.edges.iter().all(|&(a, b, r)| {
                let (a, b) = (rest[a as usize], rest[b as usize]);
                let now = (b - a).length();
                // A rebase rounds the endpoints, not the constraint's
                // rest length. Do not restart the solver for that error.
                let precision = a.abs().max(b.abs()).max_element() * (2.0 * f32::EPSILON);
                (now - r).abs() <= REST_TOLERANCE * r.max(1.0) + k.precision.max(precision)
            })
    }

    /// The grid buffer's words: counts, starts, the sorted points, each
    /// point's neighbour count and its neighbours.
    fn grid_words(&self) -> u64 {
        // The last three words identify a frozen peer grid during contact.
        let scratch = if self.key.kind == 3 {
            u64::from(self.multipliers) + 3
        } else {
            0
        };
        (u64::from(self.words[h::LAMBDAS]) + scratch).max(4)
    }
}

/// The header's per-frame words for `body` this frame.
#[allow(clippy::too_many_arguments)]
pub(crate) fn frame_header(
    words: &mut [u32],
    body: &VisualBody,
    plan: Plan,
    dt: f32,
    list: u32,
    world: Mat4,
) {
    let sub = body.substeps.clamp(1, 128);
    let keep = body.keep.clamp(0.0, 1.0);
    let keep = if let Some(g) = &body.garment {
        words[h::ITERATIONS] = g.iterations.clamp(1, 64);
        keep
    } else {
        words[h::ITERATIONS] = 1;
        keep.powf(1.0 / sub as f32)
    };
    let f = |w: &mut [u32], at: usize, v: f32| w[at] = v.to_bits();
    words[h::STEPS] = plan.steps;
    words[h::RESET] = u32::from(plan.reset);
    // Verlet stores displacement over the last integrated substep. An
    // origin-only update must not replace that interval with the next one.
    if plan.steps > 0 {
        let previous = f32::from_bits(words[h::DT]) / words[h::SUB].max(1) as f32;
        let ratio = if previous > 0.0 && !plan.reset {
            (dt / sub as f32) / previous
        } else {
            1.0
        };
        f(words, h::STEP_RATIO, ratio);
        words[h::SUB] = sub;
        f(words, h::DT, dt);
    } else {
        f(words, h::STEP_RATIO, 1.0);
    }
    words[h::TICK] = plan.first as u32;
    f(words, h::KEEP, keep);
    for k in 0..3 {
        f(words, h::GRAVITY + k, body.gravity[k]);
        f(words, h::WIND + k, body.wind[k]);
    }
    words[h::PLANAR] = u32::from(body.plane.is_some());
    f(words, h::PLANE_Z, body.plane.unwrap_or(0.0));
    f(words, h::GUST, body.gust);
    f(words, h::RADIUS, body.radius.max(0.0));
    f(words, h::FRICTION, body.friction);
    f(words, h::THICKNESS, body.thickness.max(0.0));
    let soft = body.stiffness.clamp(0.0, 1.0);
    let alpha = COMPLIANCE * ((1.0 - soft) / soft.max(1e-4)).powi(2);
    f(words, h::ALPHA_STRETCH, alpha);
    let fabric = &body.fabric;
    for (at, v) in [
        (h::WARP, fabric.warp),
        (h::WEFT, fabric.weft),
        (h::SHEAR, fabric.shear),
        (h::BEND_WARP, fabric.bend_warp),
        (h::BEND_WEFT, fabric.bend_weft),
        (h::MAX_STRETCH, fabric.max_stretch),
    ] {
        f(words, at, v.max(0.0));
    }
    f(words, h::VOLUME_K, body.volume_stiffness.clamp(0.0, 1.0));
    f(words, h::PRESSURE, body.pressure.max(0.0));
    words[h::COLLIDER_LIST] = list;
    f(words, h::BACKSTOP, body.backstop.max(0.0));
    f(words, h::DRAG, body.drag.max(0.0));
    f(words, h::LIFT, body.lift.max(0.0));
    f(words, h::DENSITY, body.density.max(0.0));
    f(words, h::BACKSTOP_RADIUS, body.backstop_radius.max(0.0));
    words[h::CAPSULES] = 0;
    words[h::CAPSULE_COUNT] = 0;
    words[h::WATERS] = 0;
    words[h::WATER_COUNT] = 0;
    let model = world.inverse();
    for (at, m) in [(h::WORLD, world), (h::MODEL, model)] {
        let rows = m.transpose().to_cols_array();
        for (k, v) in rows[..12].iter().enumerate() {
            f(words, at + k, *v);
        }
    }
}

// ---- GPU ----------------------------------------------------------------------

pub(crate) struct VisualPipelines {
    layout: wgpu::BindGroupLayout,
    surface: Deferred<wgpu::ComputePipeline>,
    garment: Deferred<wgpu::ComputePipeline>,
    freeze: Deferred<wgpu::ComputePipeline>,
    separate: Deferred<wgpu::ComputePipeline>,
    colliders: crate::scene_colliders::ColliderBuffer,
    /// This frame's collider list of each visual garment, by its key.
    pub(crate) garment_lists: std::collections::HashMap<u64, u32>,
}

/// One body's buffers and the clock of its simulation.
pub(crate) struct VisualMesh {
    pub(crate) topology: Topology,
    pub(crate) owner: u32,
    body: wgpu::Buffer,
    state: wgpu::Buffer,
    grid: wgpu::Buffer,
    group: Option<(u64, wgpu::BindGroup)>,
    /// The tick last stepped.
    last: Option<u64>,
    /// Its frame is planned and not yet recorded: were it left, the body
    /// starts again.
    pending: bool,
    origin: Vec3,
    shifted: bool,
    /// The targets of the frame before (the pins' start this frame), and
    /// a garment's skin normals.
    targets: Vec<[f32; 4]>,
    normals: Vec<[f32; 4]>,
    /// Per-frame rows after the resident topology.
    tail: Vec<u32>,
    capsules: Arc<Vec<VisualCapsule>>,
    /// This frame's plan, written by `prepare`.
    pub(super) plan: Plan,
    /// World bounds (min, max) of where it may be drawn this frame.
    pub(crate) bounds: (Vec3, Vec3),
}

impl VisualPipelines {
    pub(crate) fn new(device: &wgpu::Device) -> Self {
        let entries: Vec<_> = (0..5)
            .map(|binding| wgpu::BindGroupLayoutEntry {
                binding,
                visibility: wgpu::ShaderStages::COMPUTE,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Storage {
                        read_only: binding < 2,
                    },
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            })
            .collect();
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("visual body"),
            entries: &entries,
        });
        let pipeline = |label: &'static str, source: String, entry: &'static str| {
            let device = device.clone();
            let layout = layout.clone();
            Deferred::anywhere(move || {
                crate::traffic::create_compute_pipeline(
                    &device,
                    &wgpu::ComputePipelineDescriptor {
                        label: Some(label),
                        layout: Some(&device.create_pipeline_layout(
                            &wgpu::PipelineLayoutDescriptor {
                                label: Some("visual body"),
                                bind_group_layouts: &[Some(&layout)],
                                immediate_size: 0,
                            },
                        )),
                        module: &crate::gpu::shader_module(
                            &device,
                            wgpu::ShaderModuleDescriptor {
                                label: Some(label),
                                source: wgpu::ShaderSource::Wgsl(source.as_str().into()),
                            },
                        ),
                        entry_point: Some(entry),
                        compilation_options: Default::default(),
                        cache: crate::pipeline_cache::of(&device).as_ref(),
                    },
                )
            })
        };
        VisualPipelines {
            surface: pipeline("visual body", surface_source(), "solve"),
            garment: pipeline("visual garment", garment_source(), "solve"),
            freeze: pipeline("garment contact grid", garment_source(), "freeze_contacts"),
            separate: pipeline("garment contact", garment_source(), "separate"),
            colliders: crate::scene_colliders::ColliderBuffer::new(device, "visual colliders"),
            garment_lists: Default::default(),
            layout,
        }
    }

    /// Writes the frame's colliders for bodies with world boxes `bounds`;
    /// each body's list offset.
    pub(crate) fn write_colliders(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        colliders: &[SceneCollider],
        bounds: &[(Vec3, Vec3)],
    ) -> Vec<u32> {
        self.colliders
            .write(device, queue, colliders, &[], bounds)
            .0
    }

    fn body_buffer(device: &wgpu::Device, bytes: u64) -> wgpu::Buffer {
        crate::traffic::create_buffer(
            device,
            &wgpu::BufferDescriptor {
                label: Some("visual body"),
                size: bytes.next_power_of_two(),
                usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            },
        )
    }

    pub(crate) fn mesh(&self, device: &wgpu::Device, topology: Topology) -> VisualMesh {
        let n = u64::from(topology.points.max(1));
        // Even an empty force list has a vec4 count row.
        let body = Self::body_buffer(device, topology.words.len() as u64 * 4 + 16);
        let state = crate::traffic::create_buffer(
            device,
            &wgpu::BufferDescriptor {
                label: Some("visual body state"),
                size: n * 8 * 16,
                usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            },
        );
        let grid = crate::traffic::create_buffer(
            device,
            &wgpu::BufferDescriptor {
                label: Some("visual body grid"),
                size: topology.grid_words() * 4,
                usage: wgpu::BufferUsages::STORAGE,
                mapped_at_creation: false,
            },
        );
        VisualMesh {
            topology,
            owner: 0,
            body,
            state,
            grid,
            group: None,
            last: None,
            pending: false,
            origin: Vec3::ZERO,
            shifted: false,
            targets: Vec::new(),
            normals: Vec::new(),
            tail: Vec::new(),
            capsules: Arc::default(),
            plan: plan(None, 0),
            bounds: (Vec3::ZERO, Vec3::ZERO),
        }
    }

    /// Plans `mesh`'s frame at `tick` and writes its header and targets
    /// (the rest shape where the entity is now: `targets`, with the skin's
    /// `normals` for a garment, empty for a surface), binding it to
    /// `output`. A reset begins at `start`, and a garment is drawn `drawn`
    /// of the way from there to its cloth.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn prepare(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        mesh: &mut VisualMesh,
        body: &VisualBody,
        targets: &[Vec3],
        start: &[Vec3],
        drawn: f32,
        normals: &[Vec3],
        tick: u64,
        dt: f32,
        list: u32,
        world: Mat4,
        origin: Vec3,
        forces: &og_env::force::Forces,
        waters: &[crate::WaterBody],
        output: &wgpu::Buffer,
    ) {
        let shift = mesh.origin - origin;
        let jumped = body.garment.as_ref().is_some_and(|g| {
            g.teleport_distance > 0.
                && mesh.targets.iter().zip(targets).any(|(old, now)| {
                    (Vec3::from_slice(old) + shift).distance_squared(*now)
                        > g.teleport_distance * g.teleport_distance
                })
        });
        let scheduled = plan(mesh.last.filter(|_| !mesh.pending), tick);
        // A worn garment already has a posed starting shape, including on
        // wake. A full second of stationary preroll stalls the first frame.
        let p = if jumped || (scheduled.reset && body.garment.is_some()) {
            Plan {
                reset: true,
                steps: 1,
                first: tick,
            }
        } else {
            scheduled
        };
        mesh.plan = p;
        mesh.last = Some(tick);
        mesh.origin = origin;
        mesh.shifted = shift != Vec3::ZERO;
        // `encode` is a no-op when no tick steps and the origin did not shift,
        // so skip target/normal/header buffer rebuilds and uploads too.
        if p.steps == 0 && !p.reset && !mesh.shifted && mesh.group.is_some() {
            return;
        }
        mesh.pending = true;
        let stride = targets.len() as u64 * 16;
        for (rows, values, offset, delta) in [
            (&mut mesh.targets, targets, 2 * stride, shift),
            (&mut mesh.normals, normals, 5 * stride, Vec3::ZERO),
        ] {
            if values.is_empty() {
                continue;
            }
            let now = values.iter().map(|v| v.extend(0.0).to_array());
            if p.reset || rows.len() != values.len() {
                rows.clear();
                rows.extend(now.clone());
            } else if delta != Vec3::ZERO {
                for row in &mut *rows {
                    *row = (Vec3::from_slice(row) + delta).extend(0.0).to_array();
                }
            }
            rows.extend(now);
            crate::traffic::write_buffer(queue, &mesh.state, offset, bytemuck::cast_slice(rows));
            rows.drain(..values.len());
        }
        if p.reset || drawn < 1.0 {
            let rows: Vec<_> = start.iter().map(|v| v.extend(0.0).to_array()).collect();
            crate::traffic::write_buffer(
                queue,
                &mesh.state,
                7 * stride,
                bytemuck::cast_slice(&rows),
            );
        }
        let tail_at = mesh.topology.words.len();
        let header = &mut mesh.topology.words[..h::LEN];
        let tail = &mut mesh.tail;
        tail.clear();
        frame_header(header, body, p, dt, list, world);
        header[h::OWNER] = mesh.owner;
        header[h::DRAWN] = drawn.to_bits();
        for k in 0..3 {
            header[h::SHIFT + k] = shift[k].to_bits();
        }
        header[h::FORCES] = tail_at as u32;
        tail.extend(
            crate::particles_gpu::pack_fields(forces)
                .iter()
                .flatten()
                .map(|v| v.to_bits()),
        );
        if let Some(garment) = &body.garment {
            header[h::CAPSULES] = (tail_at + tail.len()) as u32;
            header[h::CAPSULE_COUNT] = garment.capsules.len() as u32;
            for (i, &c) in garment.capsules.iter().enumerate() {
                let old = if p.reset || mesh.capsules.len() != garment.capsules.len() {
                    c
                } else {
                    let prev = mesh.capsules[i];
                    VisualCapsule {
                        a: prev.a + shift,
                        b: prev.b + shift,
                        ..prev
                    }
                };
                for cap in [old, c] {
                    for v in [
                        cap.a.extend(cap.radius_a.max(0.)),
                        cap.b.extend(cap.radius_b.max(0.)),
                    ] {
                        tail.extend(v.to_array().map(f32::to_bits));
                    }
                }
            }
            mesh.capsules = garment.capsules.clone();
        }
        if !waters.is_empty() {
            let waters_at = (tail_at + tail.len()) as u32;
            let mut count = 0u32;
            for w in waters {
                if w.depth <= 0.0 {
                    continue;
                }
                let origin_w = w.transform.transform_point3(Vec3::ZERO);
                let (cx, sy, cz, hx, hz) = match &w.form {
                    crate::WaterForm::Sea(s) => {
                        if s.endless {
                            (origin_w.x, origin_w.y, origin_w.z, -1.0, -1.0)
                        } else {
                            (
                                origin_w.x,
                                origin_w.y,
                                origin_w.z,
                                s.size.x * 0.5,
                                s.size.y * 0.5,
                            )
                        }
                    }
                    crate::WaterForm::Lake(l) => match &l.outline {
                        crate::LakeOutline::Rect(sz) => {
                            (origin_w.x, origin_w.y, origin_w.z, sz.x * 0.5, sz.y * 0.5)
                        }
                        crate::LakeOutline::Mesh { field, .. } => {
                            let (lo, hi) = field.bounds_xz();
                            let c = (lo + hi) * 0.5;
                            let h = (hi - lo) * 0.5;
                            (c.x, field.mean_y(), c.y, h.x, h.y)
                        }
                    },
                    crate::WaterForm::River(r) => {
                        let (lo, hi) = r.course.bounds_xz();
                        let c = (lo + hi) * 0.5;
                        let h = (hi - lo) * 0.5;
                        (c.x, r.course.mean_y(), c.y, h.x, h.y)
                    }
                };
                tail.extend(
                    [cx, sy, cz, w.depth, hx, hz, 0.0, 0.0]
                        .into_iter()
                        .map(f32::to_bits),
                );
                count += 1;
            }
            if count > 0 {
                header[h::WATERS] = waters_at;
                header[h::WATER_COUNT] = count;
            }
        }
        let bytes = (tail_at + tail.len()) as u64 * 4;
        if bytes > mesh.body.size() {
            mesh.body = Self::body_buffer(device, bytes);
            mesh.group = None;
        }
        if mesh.group.is_none() {
            crate::traffic::write_buffer(
                queue,
                &mesh.body,
                0,
                bytemuck::cast_slice(&mesh.topology.words),
            );
        } else {
            crate::traffic::write_buffer(queue, &mesh.body, 0, bytemuck::cast_slice(header));
        }
        crate::traffic::write_buffer(
            queue,
            &mesh.body,
            tail_at as u64 * 4,
            bytemuck::cast_slice(tail),
        );
        if mesh
            .group
            .as_ref()
            .is_none_or(|(g, _)| *g != self.colliders.generation)
        {
            mesh.group = Some((
                self.colliders.generation,
                self.group(device, mesh, output, self.colliders.buffer(), &mesh.grid),
            ));
        }
    }

    fn group(
        &self,
        device: &wgpu::Device,
        mesh: &VisualMesh,
        output: &wgpu::Buffer,
        colliders: &wgpu::Buffer,
        grid: &wgpu::Buffer,
    ) -> wgpu::BindGroup {
        let entries: Vec<_> = [&mesh.body, colliders, &mesh.state, grid, output]
            .into_iter()
            .enumerate()
            .map(|(i, b)| wgpu::BindGroupEntry {
                binding: i as u32,
                resource: b.as_entire_binding(),
            })
            .collect();
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("visual body"),
            layout: &self.layout,
            entries: &entries,
        })
    }

    pub(crate) fn freeze_contacts(&self, encoder: &mut crate::Encoder, mesh: &VisualMesh) {
        let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("garment contact grid"),
            timestamp_writes: None,
        });
        pass.set_pipeline(self.freeze.wait());
        pass.set_bind_group(0, &mesh.group.as_ref().expect("prepared garment").1, &[]);
        pass.dispatch_workgroups(1, 1, 1);
    }

    pub(crate) fn separate(
        &self,
        device: &wgpu::Device,
        encoder: &mut crate::Encoder,
        mesh: &VisualMesh,
        peer: &VisualMesh,
        output: &wgpu::Buffer,
    ) {
        debug_assert!(mesh.plan.steps > 0);
        let group = self.group(device, mesh, output, &peer.state, &peer.grid);
        let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("garment contact"),
            timestamp_writes: None,
        });
        pass.set_pipeline(self.separate.wait());
        pass.set_bind_group(0, &group, &[]);
        pass.dispatch_workgroups(mesh.topology.points.div_ceil(128), 1, 1);
    }

    /// Records the frame of every body `due`, in one pass: bodies share no
    /// buffer they write, so the GPU solves them side by side.
    pub(crate) fn encode(
        &self,
        encoder: &mut crate::Encoder,
        due: &[wgpu::BindGroup],
        garment: bool,
    ) {
        if due.is_empty() {
            return;
        }
        let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("visual body"),
            timestamp_writes: None,
        });
        pass.set_pipeline(if garment {
            self.garment.wait()
        } else {
            self.surface.wait()
        });
        for group in due {
            pass.set_bind_group(0, group, &[]);
            pass.dispatch_workgroups(1, 1, 1);
        }
    }
}

impl VisualMesh {
    /// What this frame solves it with; nothing when it steps no tick.
    pub(crate) fn due(&mut self) -> Option<wgpu::BindGroup> {
        self.pending = false;
        let (_, group) = self.group.as_ref()?;
        (self.plan.steps > 0 || self.plan.reset || self.shifted).then(|| group.clone())
    }

    pub(crate) fn bytes(&self) -> u64 {
        self.body.size() + self.state.size() + self.grid.size()
    }
}

/// The world box of `points` grown by `margin`.
pub(crate) fn grown_bounds(points: &[Vec3], margin: f32) -> (Vec3, Vec3) {
    let (lo, hi) = points.iter().fold(
        (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)),
        |(lo, hi), p| (lo.min(*p), hi.max(*p)),
    );
    (lo - Vec3::splat(margin), hi + Vec3::splat(margin))
}

/// The coarse rest mesh's points and triangles.
pub(crate) fn rest_of(mesh: &MeshData) -> (Vec<Vec3>, Vec<[u32; 3]>) {
    (
        mesh.vertices
            .iter()
            .map(|v| Vec3::from(v.position))
            .collect(),
        mesh.indices.as_chunks::<3>().0.to_vec(),
    )
}

#[cfg(test)]
#[allow(clippy::disallowed_methods)]
mod tests {
    use super::*;

    /// A strip `long` by 0.04 m of points `spacing` apart, held up to the
    /// origin and two rows behind it, and how far its free end's middle came
    /// from there after 300 ticks, on the GPU.
    fn tip(
        renderer: &crate::Renderer,
        along: Vec3,
        long: f32,
        spacing: f32,
        body: VisualBody,
    ) -> Vec3 {
        let (device, queue) = (renderer.device(), renderer.queue());
        let (columns, back) = ((0.04 / spacing).round() as u32 + 1, 2);
        let rows = (long / spacing).round() as u32 + back + 1;
        let (mut rest, mut reach, mut triangles) = (Vec::new(), Vec::new(), Vec::new());
        for r in 0..rows {
            for c in 0..columns {
                let out = (r as f32 - back as f32) * spacing;
                rest.push(along * out + Vec3::Z * (c as f32 * spacing - 0.02));
                reach.push(if r > back { 10.0 } else { 0.0 });
                if r + 1 < rows && c + 1 < columns {
                    let a = r * columns + c;
                    let (b, d, e) = (a + 1, a + columns, a + columns + 1);
                    triangles.extend(if (r + c) % 2 == 0 {
                        [[a, d, b], [b, d, e]]
                    } else {
                        [[a, d, e], [a, e, b]]
                    });
                }
            }
        }
        let n = rest.len();
        let normals = vec![Vec3::Y; n];
        let body = VisualBody {
            reach: reach.into(),
            backstop: 1e3,
            substeps: 16,
            keep: og_core::math::damping_keep(6.0, 1.0 / 960.0),
            drag: 0.0,
            lift: 0.0,
            garment: Some(VisualGarment {
                iterations: 24,
                rest: Arc::new(rest.clone()),
                normals: Arc::new(normals.clone()),
                ..Default::default()
            }),
            ..body
        };
        let mut solver = VisualPipelines::new(device);
        let list = solver.write_colliders(device, queue, &[], &[(Vec3::ZERO, Vec3::ZERO)])[0];
        let mut mesh = solver.mesh(device, Topology::build(None, &body, &rest, &triangles));
        let size = n as u64 * 16;
        let buffer = |usage| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: None,
                size,
                usage,
                mapped_at_creation: false,
            })
        };
        let output = buffer(wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC);
        let read = buffer(wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ);
        for tick in 1..=300 {
            solver.prepare(
                device,
                queue,
                &mut mesh,
                &body,
                &rest,
                &rest,
                1.0,
                &normals,
                tick,
                1.0 / 60.0,
                list,
                Mat4::IDENTITY,
                Vec3::ZERO,
                &Default::default(),
                &[],
                &output,
            );
            let mut encoder =
                crate::Encoder::untimed(device.create_command_encoder(&Default::default()));
            solver.encode(&mut encoder, &[mesh.due().expect("a tick")], true);
            if tick == 300 {
                encoder.copy_buffer_to_buffer(&output, 0, &read, 0, size);
            }
            queue.submit([encoder.finish()]);
        }
        read.slice(..).map_async(wgpu::MapMode::Read, |_| {});
        device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
        let data = read.slice(..).get_mapped_range().unwrap();
        let off: &[[f32; 4]] = bytemuck::cast_slice(&data);
        let last = n - columns as usize..n;
        last.map(|i| rest[i] + Vec3::from_slice(&off[i]))
            .sum::<Vec3>()
            / columns as f32
    }

    /// Is it more than a twentieth from what it should be, or no number?
    fn off(is: f32, should: f32) -> bool {
        let by = (is / should - 1.0).abs();
        by.is_nan() || by >= 0.05
    }

    /// The laws og-physics' tests/fabric.rs holds the solver on the CPU to.
    #[test]
    #[ignore = "requires GPU"]
    fn cloth_bends_and_stretches_on_the_gpu_as_its_fabric_says() {
        let renderer = crate::Renderer::new_blocking(&crate::RenderDesc {
            width: 16,
            height: 16,
            ..Default::default()
        })
        .unwrap();
        let firm = Fabric {
            warp: 5000.0,
            weft: 5000.0,
            shear: 500.0,
            ..Fabric::named(0).unwrap()
        };
        let mut wrong = Vec::new();
        for (length, spacing) in [(0.06f32, 0.02f32), (0.06, 0.01), (0.1, 0.02)] {
            let bend = 0.5 * 9.81 * length * length * length;
            let fabric = Fabric {
                bend_warp: bend,
                bend_weft: 8.0 * bend,
                ..firm
            };
            let body = VisualBody {
                density: 0.5,
                fabric,
                ..Default::default()
            };
            let half = spacing * 0.5;
            let tip = tip(&renderer, Vec3::X, 2.0 * length, spacing, body) + Vec3::X * half;
            let angle = og_core::math::atan2(-tip.y, tip.x);
            let share = og_core::math::cos(angle * 0.5) / (8.0 * -tip.y / tip.x);
            let share = og_core::math::cbrt(share);
            let what = (length, spacing, (2.0 * length + half) * share);
            println!("bending length, spacing, measured: {what:?}");
            if off(what.2, length) {
                wrong.push(what);
            }
        }
        for (warp, spacing) in [(1500.0f32, 0.04f32), (1500.0, 0.02), (4000.0, 0.04)] {
            let body = VisualBody {
                density: 1.0,
                gravity: Vec3::NEG_Y * 9.81 * 5.0,
                fabric: Fabric {
                    warp,
                    weft: 3.0 * warp,
                    ..firm
                },
                ..Default::default()
            };
            let should = 9.81 * 5.0 * 0.4 * 0.4 / (2.0 * warp);
            let by = -tip(&renderer, Vec3::NEG_Y, 0.4, spacing, body).y - 0.4;
            println!("{warp} N/m at {spacing}: {by} of {should}");
            if off(by, should) {
                wrong.push((warp, should, by));
            }
        }
        assert!(wrong.is_empty(), "{wrong:?}");
    }
}
