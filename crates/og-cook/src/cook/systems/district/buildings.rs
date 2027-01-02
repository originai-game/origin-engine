//! Buildings on a terrain's plots (`file.buildings`): each plot the
//! terrain's plots stages laid (its cooked `settled.plots`, never
//! regenerated) takes a rule by the game's bounds and weights, and
//! og-shape's building mechanism builds the rule's building on the cooked
//! heights under it. Everything is terrain-local, as the plots are.
//!
//! The rules and what a building becomes are shared with districts
//! (`file.district`), which stand the same rules on their lots:
//!
//! Each building is its own entity in its own frame (its footprint's
//! middle at its ground floor), so it is culled, detailed and lit as
//! itself: a model per storey (`<id>#storey-<k>`, a primitive per
//! material, each label's material drawn from the library per building,
//! cooked as architecture: no prop face budget), a reflection probe per
//! storey boxed to its rooms, its solid surfaces as one triangle mesh
//! (`<id>#collision`, which its og.Collider of shape trimesh names and a
//! navmesh bake walks) and each of `Built::doors` with a leaf an og.Door
//! child (one model per leaf alike) with a navmesh link of its own id.
//! Here the pieces the openings, corners and furnishing rules place are
//! `<asset>#instances`, drawn and collided per kind as a scatter's.

use glam::{DQuat, DVec2, Vec3};
use og_core::form::Form;
use og_core::hash::splitmix64;
use og_render_data::instances::{Instance, InstanceSet};
use og_shape::generators::Mesh;
use og_shape::generators::building::{self as b, Ground};
use og_shape::generators::layout::{Poly, grown};
use serde_json::json;

use super::build::{Acc, Library, add_mesh};
use super::*;
use crate::cook::source_content::Graph;
use crate::cook::source_schemas::procedural::{
    BuildingsInput, BuildingsRule, ScatterRole, ScatterTarget,
};

/// The derived outputs every buildings asset declares.
pub(crate) fn outputs() -> BTreeMap<String, String> {
    BTreeMap::from([(scene::INSTANCES.into(), "instances".into())])
}

/// A unit draw from `seed`.
fn unit(seed: u64) -> f64 {
    (splitmix64(seed) >> 11) as f64 / (1u64 << 53) as f64
}

fn area(q: &[DVec2]) -> f64 {
    let n = q.len();
    (0..n)
        .map(|i| q[i].perp_dot(q[(i + 1) % n]))
        .sum::<f64>()
        .abs()
        / 2.0
}

/// What edge `i` of a plot faces: what `sides` says, or of a plot that knows
/// none (a terrain's, four corners from its frontage on) its place.
fn faces(sides: &[b::Sides], i: usize) -> b::Sides {
    sides.get(i).copied().unwrap_or(match i {
        0 => b::Sides::Front,
        2 => b::Sides::Back,
        _ => b::Sides::Sides,
    })
}

/// `q` (convex) with each edge moved in by what it faces ([`faces`]): `front`,
/// `side` or `back`, its first edge first still. One the others leave nothing
/// of is gone.
fn setback(
    q: &[DVec2],
    sides: &[b::Sides],
    [front, side, back]: [f64; 3],
) -> Result<Vec<DVec2>, String> {
    let edges = Poly {
        points: q.to_vec(),
        streets: (0..q.len()).map(Some).collect(),
    };
    let around = edges.ccw();
    let by: Vec<f64> = (around.streets.iter().flatten())
        .map(|&i| match faces(sides, i) {
            b::Sides::Front => -front,
            b::Sides::Back => -back,
            _ => -side,
        })
        .collect();
    let left = grown(&around.points, &by).and_then(|p| {
        let first =
            (0..p.len()).position(|i| p.streets[i].and_then(|k| around.streets[k]) == Some(0))?;
        let mut points = p.points;
        points.rotate_left(first);
        if around.points != q {
            // The plot runs the other way round.
            points[..].reverse();
            points.rotate_right(2);
        }
        Some(points)
    });
    left.ok_or_else(|| format!("a setback of {front}/{side}/{back} m leaves the plot no footprint"))
}

/// The way out of `q` over its edge `i`.
fn outward(q: &[DVec2], i: usize) -> DVec2 {
    let (a, c) = (q[i], q[(i + 1) % q.len()]);
    let mid = q.iter().copied().sum::<DVec2>() / q.len() as f64;
    let out = (c - a).normalize_or_zero().perp();
    if out.dot(mid - a) > 0.0 { -out } else { out }
}

/// `outline` (metres along the frontage of plot `q` from its middle, and in
/// from it) where it stands on `q`: turned, never mirrored. Err: some of it
/// lies outside `within`, the plot (convex) or what a setback leaves of it.
fn stand(q: &[DVec2], within: &[DVec2], outline: &[DVec2]) -> Result<Vec<DVec2>, String> {
    let turn = |p: &[DVec2]| {
        let n = p.len();
        (0..n)
            .map(|i| p[i].perp_dot(p[(i + 1) % n]))
            .sum::<f64>()
            .signum()
    };
    let along = (q[1] - q[0]).normalize_or_zero() * turn(q);
    let front = (q[0] + q[1]) / 2.0;
    let out: Vec<DVec2> = outline
        .iter()
        .map(|p| front + along * p.x + along.perp() * p.y)
        .collect();
    let (n, side) = (within.len(), turn(within));
    let past = out
        .iter()
        .flat_map(|p| {
            (0..n).map(|i| {
                let e = (within[(i + 1) % n] - within[i]).normalize_or_zero();
                -side * e.perp_dot(*p - within[i])
            })
        })
        .fold(0.0, f64::max);
    if past > 1e-6 {
        return Err(format!("its footprint reaches {past:.2} m past the plot"));
    }
    Ok(out)
}

/// A rule: which plots (or lots) it takes and the building it puts on
/// one, its plot, ground and seed left to the plot, and its footprint too
/// unless it has its own.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Rule {
    pub weight: f64,
    pub area: Option<[f64; 2]>,
    pub frontage: Option<[f64; 2]>,
    pub slope: Option<f64>,
    pub setback: Option<[f64; 3]>,
    pub building: b::Building,
}

impl Rule {
    /// The rule a `file.buildings` declares, its building in the look's `form`.
    fn of(r: &BuildingsRule, form: Form) -> Result<Rule, String> {
        let building = og_generation::building_of(&r.building.0)?;
        Ok(Rule {
            weight: r.weight.unwrap_or(1.0),
            area: r.area,
            frontage: r.frontage,
            slope: r.slope,
            setback: r.setback,
            building: b::Building { form, ..building },
        })
    }

    /// Whether it takes a plot of `area` m², `frontage` m and `slope`°.
    fn takes(&self, area: f64, frontage: f64, slope: f64) -> bool {
        let within = |r: Option<[f64; 2]>, v: f64| r.is_none_or(|[lo, hi]| v >= lo && v <= hi);
        within(self.area, area)
            && within(self.frontage, frontage)
            && self.slope.is_none_or(|s| slope <= s)
    }
}

/// The building that stands on plot `q` (its first edge its frontage, each
/// edge facing what `sides` says; empty: see [`faces`]; those `joined` along
/// another's plot) of `slope`°: among
/// the rules (each with its index) that take it, the one `draw` picks by
/// weight first, then the others in their order; the first whose building fits (its setback leaves a footprint, its own lies
/// inside that, and it builds on the `ground` under it) stands, seeded `seed`,
/// returned with its rule's index. Err: no rule's fits, with why each rule's
/// building would not build there (empty: no rule takes the plot).
pub(crate) fn raise(
    rules: &[(usize, &Rule)],
    q: &[DVec2],
    (sides, joined): (&[b::Sides], &[bool]),
    slope: f64,
    draw: u64,
    seed: u64,
    ground: &dyn Fn(&[DVec2]) -> Ground,
) -> Result<(usize, b::Building, b::Built), Vec<String>> {
    let frontage = q[0].distance(q[1]);
    let accepted: Vec<(usize, &Rule)> = rules
        .iter()
        .copied()
        .filter(|(_, r)| r.takes(area(q), frontage, slope))
        .collect();
    let total: f64 = accepted.iter().map(|(_, r)| r.weight).sum();
    if total <= 0.0 {
        return Err(Vec::new());
    }
    let mut at = unit(draw) * total;
    let first = accepted
        .iter()
        .position(|(_, r)| {
            at -= r.weight;
            at < 0.0
        })
        .unwrap_or(accepted.len() - 1);
    let mut why = Vec::new();
    for (i, rule) in (0..accepted.len()).map(|k| accepted[(first + k) % accepted.len()]) {
        let mut footprint = match rule.setback {
            Some(sb) => match setback(q, sides, sb) {
                Ok(f) => f,
                Err(e) => {
                    why.push(format!("rule {i}'s building: {e}"));
                    continue;
                }
            },
            None => q.to_vec(),
        };
        let mut desc = rule.building.clone();
        if !desc.footprint.is_empty() {
            footprint = match stand(q, &footprint, &desc.footprint) {
                Ok(f) => f,
                Err(e) => {
                    why.push(format!("rule {i}'s building: {e}"));
                    continue;
                }
            };
        }
        desc.ground = Some(ground(&footprint));
        desc.footprint = footprint;
        desc.plot = q.to_vec();
        desc.faces = (sides.iter().enumerate())
            .map(|(i, side)| (outward(q, i), *side))
            .collect();
        desc.joined = (0..q.len())
            .filter(|&i| joined.get(i) == Some(&true))
            .map(|i| (outward(q, i), outward(q, i).dot(q[i])))
            .collect();
        desc.seed = seed;
        match b::build(&desc) {
            Ok(made) => return Ok((i, desc, made)),
            Err(e) => why.push(format!("rule {i}'s building: {e}")),
        }
    }
    Err(why)
}

/// A plot (or lot) the rules were asked to build on.
pub(crate) struct Place {
    pub name: String,
    pub footprint: Vec<DVec2>,
    pub sides: Vec<b::Sides>,
    /// Which edges another's plot runs along too (a lot's `joined`; empty: none).
    pub joined: Vec<bool>,
    pub slope: f64,
    pub seed: u64,
}

/// A plot's frontage and how deep it goes in from it, and the plot with
/// each made `more` metres longer.
fn resized(q: &[DVec2], more: [f64; 2]) -> ([f64; 2], Vec<DVec2>) {
    let along = (q[1] - q[0]).normalize_or_zero();
    let front = (q[0] + q[1]) / 2.0;
    let mid = q.iter().copied().sum::<DVec2>() / q.len() as f64;
    let inward = along.perp() * (mid - front).dot(along.perp()).signum();
    let size = [
        q[0].distance(q[1]),
        q.iter()
            .map(|p| (p - front).dot(inward))
            .fold(0.0, f64::max),
    ];
    let by = [0, 1].map(|k| (size[k] + more[k]) / size[k]);
    let grown = q
        .iter()
        .map(|p| {
            let at = p - front;
            front + along * at.dot(along) * by[0] + inward * at.dot(inward) * by[1]
        })
        .collect();
    (size, grown)
}

/// Why rule `i`, which stood nowhere, fits none of `places`, and how much
/// wider or deeper (or narrower, or shallower) the one that comes nearest
/// would have to be; `None` where it fits one and only was not drawn.
pub(crate) fn misfit(
    i: usize,
    rule: &Rule,
    places: &[&Place],
    ground: &dyn Fn(&[DVec2]) -> Ground,
) -> Option<String> {
    /// How far a plot's size is searched, and how finely (m).
    const FAR: f64 = 12.0;
    const STEP: f64 = 0.1;
    let on = |p: &Place, more: [f64; 2]| {
        let (_, q) = resized(&p.footprint, more);
        raise(
            &[(i, rule)],
            &q,
            (&p.sides, &p.joined),
            p.slope,
            0,
            p.seed,
            ground,
        )
    };
    if rule.weight <= 0.0 || places.iter().any(|p| on(p, [0.0; 2]).is_ok()) {
        return None;
    }
    let size = |p: &Place| resized(&p.footprint, [0.0; 2]).0;
    let by = |f: &dyn Fn([f64; 2]) -> f64| {
        places
            .iter()
            .max_by(|a, b| f(size(a)).total_cmp(&f(size(b))))
    };
    // The widest, the deepest and the largest come nearest to a building too
    // big for them, the smallest to bounds that keep to small ones.
    let near = [
        by(&|[w, d]| w * d)?,
        by(&|[w, _]| w)?,
        by(&|[_, d]| d)?,
        by(&|[w, d]| -w * d)?,
    ];
    let why = |p: &Place| match on(p, [0.0; 2]) {
        Err(e) if !e.is_empty() => e.join("; "),
        _ => format!(
            "its bounds leave out a plot of {:.0} m² at {:.0}°",
            area(&p.footprint),
            p.slope
        ),
    };
    let named = |p: &Place| {
        let [w, d] = size(p);
        format!("{} ({w:.1} m wide, {d:.1} m deep)", p.name)
    };
    let head = format!("building rule {i} stands nowhere, others taking its place");
    let mut more = STEP;
    while more <= FAR {
        for (change, to) in [
            ([more, 0.0], "wider"),
            ([0.0, more], "deeper"),
            ([-more, 0.0], "narrower"),
            ([0.0, -more], "shallower"),
        ] {
            for p in near {
                let [w, d] = size(p);
                if w + change[0] > STEP && d + change[1] > STEP && on(p, change).is_ok() {
                    return Some(format!(
                        "{head}: the nearest to fit it, {}, would have to be {more:.1} m {to} ({})",
                        named(p),
                        why(p)
                    ));
                }
            }
        }
        more += STEP;
    }
    Some(format!("{head}: on {}, {}", named(near[0]), why(near[0])))
}

/// The terrain's heights round `q` (terrain-local x and z), two samples
/// past it, as the building's ground.
fn ground_under(f: &crate::cook::systems::terrain::Field, q: &[DVec2]) -> Ground {
    let (columns, rows) = (f.columns as usize, f.rows as usize);
    let spacing = DVec2::new(
        f64::from(f.size[0]) / (columns - 1).max(1) as f64,
        f64::from(f.size[1]) / (rows - 1).max(1) as f64,
    );
    let half = DVec2::new(
        spacing.x * (columns - 1) as f64 * 0.5,
        spacing.y * (rows - 1) as f64 * 0.5,
    );
    let lo = q.iter().fold(DVec2::INFINITY, |a, p| a.min(*p));
    let hi = q.iter().fold(DVec2::NEG_INFINITY, |a, p| a.max(*p));
    let index = |v: f64, s: f64, h: f64, n: usize, round: fn(f64) -> f64| {
        (round((v + h) / s) as i64).clamp(0, n as i64 - 1) as usize
    };
    let c0 = index(lo.x, spacing.x, half.x, columns, f64::floor).saturating_sub(2);
    let r0 = index(lo.y, spacing.y, half.y, rows, f64::floor).saturating_sub(2);
    let c1 = (index(hi.x, spacing.x, half.x, columns, f64::ceil) + 2).min(columns - 1);
    let r1 = (index(hi.y, spacing.y, half.y, rows, f64::ceil) + 2).min(rows - 1);
    let (c1, r1) = (c1.max(c0 + 1), r1.max(r0 + 1));
    let mut heights = Vec::with_capacity((c1 - c0 + 1) * (r1 - r0 + 1));
    for r in r0..=r1 {
        heights.extend_from_slice(&f.heights[r * columns + c0..=r * columns + c1]);
    }
    Ground {
        spacing,
        start: DVec2::new(
            c0 as f64 - half.x / spacing.x,
            r0 as f64 - half.y / spacing.y,
        ),
        columns: c1 - c0 + 1,
        rows: r1 - r0 + 1,
        heights,
    }
}

/// One mesh's glb, positions with flat-shaded normals, for a collider.
pub(crate) fn collision_glb(m: &Mesh) -> Result<Vec<u8>, String> {
    let mut flat = Mesh::default();
    for t in m.indices.as_chunks::<3>().0 {
        let p = t.map(|i| Vec3::from_array(m.positions[i as usize]));
        let n = (p[1] - p[0]).cross(p[2] - p[0]).normalize_or(Vec3::Y);
        for q in p {
            flat.indices.push(flat.positions.len() as u32);
            flat.positions.push(q.to_array());
            flat.normals.push(n.to_array());
            flat.uvs.push([0.0, 0.0]);
            flat.colors.push([1.0; 4]);
        }
    }
    let mut bin = crate::cook::vox::Bin::default();
    let prim = glb::primitive(&mut bin, &flat, 0);
    bin.finish(json!({
        "asset": { "version": "2.0", "generator": "og-cook type buildings" },
        "scene": 0,
        "scenes": [{ "nodes": [0] }],
        "nodes": [{ "name": "collision", "mesh": 0 }],
        "meshes": [{ "name": "collision", "primitives": [prim] }],
        "materials": [{ "name": "collision" }],
    }))
}

/// `m`'s triangles split by the storey their middle stands in: storey `k`
/// from `floors[k]` up to the next storey's floor (the last one up to the
/// roof's top; anything under the ground floor, its foundation and steps,
/// is the ground floor's).
fn by_storey(m: &Mesh, floors: &[f64]) -> Vec<Mesh> {
    let mut out = vec![Mesh::default(); floors.len()];
    let mut seen: Vec<Vec<u32>> = vec![vec![u32::MAX; m.positions.len()]; floors.len()];
    for t in m.indices.as_chunks::<3>().0 {
        let y = t
            .iter()
            .map(|&i| f64::from(m.positions[i as usize][1]))
            .sum::<f64>()
            / 3.0;
        let k = floors.iter().skip(1).filter(|f| y >= **f - 1e-4).count();
        let o = &mut out[k];
        for &i in t {
            let s = &mut seen[k][i as usize];
            if *s == u32::MAX {
                *s = o.positions.len() as u32;
                o.positions.push(m.positions[i as usize]);
                o.normals.push(m.normals[i as usize]);
                o.uvs.push(m.uvs[i as usize]);
                o.colors.extend(m.colors.get(i as usize));
            }
            o.indices.push(*s);
        }
    }
    out
}

/// What a storey's windows are kept under among its triangles, after their
/// material's name.
const WINDOWS: &str = " windows";

/// `m`, a building's panes (a quad each, their uvs in metres from a corner),
/// with uvs that say which room each is before and which pane it is
/// (`extras.ogMaterial.windowRooms`), and how many rooms have one. A room is
/// one of `made`'s; without an interior, four metres of a floor.
fn windows(m: &Mesh, made: &b::Built) -> (Mesh, u32) {
    let mut out = m.clone();
    let mut rooms: BTreeMap<[i64; 4], u32> = BTreeMap::new();
    for (n, i) in (0..m.positions.len()).step_by(4).enumerate() {
        let p: [Vec3; 4] = std::array::from_fn(|k| Vec3::from(m.positions[i + k]));
        let mid = p.iter().sum::<Vec3>() / 4.0;
        // Half a metre in from the pane, past the wall.
        let within = (mid - Vec3::from(m.normals[i]) * 0.5).as_dvec3();
        let room = (made.rooms.iter().enumerate())
            .filter(|(_, r)| r.floor <= within.y && r.holds(DVec2::new(within.x, within.z)))
            .max_by(|(_, a), (_, b)| a.floor.total_cmp(&b.floor));
        let key = room.map_or_else(
            || {
                let [x, y, z] = [(mid.x, 4.0), (mid.y, 3.0), (mid.z, 4.0)]
                    .map(|(at, step)| (at / step).floor() as i64);
                [1, x, y, z]
            },
            |(r, _)| [0, r as i64, 0, 0],
        );
        let next = rooms.len() as u32;
        let room = *rooms.entry(key).or_insert(next);
        // Metres across, and down from its foot (`Acc::poly`).
        let over = |k: usize| {
            let of = m.uvs[i..i + 4].iter().map(|uv| uv[k].abs());
            of.fold(1e-3, f32::max)
        };
        let size = [over(0), over(1)];
        for uv in &mut out.uvs[i..i + 4] {
            *uv = [
                2.0 * room as f32 + uv[0].abs() / size[0],
                2.0 * n as f32 + uv[1].abs() / size[1],
            ];
        }
    }
    (out, rooms.len() as u32)
}

/// The glb of `acc` with the library's materials it uses, its [`WINDOWS`]
/// before `rooms` rooms.
pub(super) fn model_glb(
    acc: &Acc,
    materials: &[parse::Material],
    depth: usize,
    rooms: u32,
) -> Result<Vec<u8>, String> {
    let used: BTreeSet<&str> = acc.keys().map(String::as_str).collect();
    let mats: Vec<&parse::Material> = materials
        .iter()
        .filter(|m| used.contains(m.name.as_str()))
        .collect();
    let windows: Vec<parse::Material> = (materials.iter())
        .map(|m| (format!("{}{WINDOWS}", m.name), m))
        .filter(|(name, _)| used.contains(name.as_str()))
        .map(|(name, m)| parse::Material {
            name,
            window_rooms: rooms,
            ..m.clone()
        })
        .collect();
    let mats: Vec<&parse::Material> = mats.into_iter().chain(&windows).collect();
    glb::write(acc, &mats, &|id| format!("{}{id}", "../".repeat(depth)))
}

/// Where a storey's reflection probe captures from and the box it
/// reaches: the storey's rooms' bounds from floor to the next floor,
/// centred on the bounds' middle, or (when that stands in or beside a
/// partition) on the middle of the largest room clear of every wall,
/// shrunk to stay inside the bounds so it never reaches the facades.
fn probe_box(rooms: &[&b::Room], floor: f64, up: f64) -> Option<(DVec2, DVec2)> {
    let pts = rooms.iter().flat_map(|r| r.polygon.iter().copied());
    let (lo, hi) = pts.fold((DVec2::INFINITY, DVec2::NEG_INFINITY), |(l, h), p| {
        (l.min(p), h.max(p))
    });
    if !(hi.x > lo.x && hi.y > lo.y && up > floor) {
        return None;
    }
    let clear = |p: DVec2| {
        rooms.iter().all(|r| {
            let n = r.polygon.len();
            (0..n).all(|i| {
                let (a, c) = (r.polygon[i], r.polygon[(i + 1) % n]);
                let e = c - a;
                let t = ((p - a).dot(e) / e.length_squared().max(1e-12)).clamp(0.0, 1.0);
                p.distance(a + e * t) >= 0.3
            })
        })
    };
    let mid = (lo + hi) / 2.0;
    let mut by_area: Vec<&&b::Room> = rooms.iter().collect();
    by_area.sort_by(|x, y| area(&y.polygon).total_cmp(&area(&x.polygon)));
    let at = std::iter::once(mid)
        .chain(
            by_area
                .iter()
                .map(|r| r.polygon.iter().copied().sum::<DVec2>() / r.polygon.len() as f64),
        )
        .find(|p| clear(*p))?;
    let half = (hi - lo) / 2.0 - (at - mid).abs();
    (half.x > 0.5 && half.y > 0.5).then_some((at, half * 2.0))
}

/// What stands buildings up as entities: the library their parts draw
/// from, the models made so far by asset id, the leaves' shared models
/// and the navmesh links numbered so far, for one asset at `rel`.
pub(crate) struct Raiser<'a> {
    pub(super) library: Library<'a>,
    materials: &'a [parse::Material],
    rel: &'a str,
    pub models: Vec<(String, Vec<u8>)>,
    leaves: BTreeMap<u64, String>,
    pub(super) link: u32,
}

impl<'a> Raiser<'a> {
    pub(crate) fn new(materials: &'a [parse::Material], rel: &'a str) -> Raiser<'a> {
        Raiser {
            library: Library::new(materials),
            materials,
            rel,
            models: Vec::new(),
            leaves: BTreeMap::new(),
            link: 0,
        }
    }

    /// `made` (built from `desc`) as entity `name`, its models under
    /// `id`, standing at `at` in its scene (its own frame's origin there),
    /// and the height of its highest point. `whose` names it in errors.
    pub(crate) fn entity(
        &mut self,
        desc: &b::Building,
        made: &b::Built,
        id: &str,
        name: &str,
        at: glam::DVec3,
        whose: &str,
    ) -> Result<(serde_json::Value, f64), String> {
        let depth = self.rel.matches('/').count();
        // The building's own frame: its footprint's middle at its ground
        // floor, so its levels of detail, its culling and its probes are
        // its own.
        let mid = desc.footprint.iter().copied().sum::<DVec2>() / desc.footprint.len() as f64;
        let origin = glam::DVec3::new(mid.x, made.floor, mid.y);
        let mut floors: Vec<f64> = made.rooms.iter().map(|r| r.floor).collect();
        floors.sort_by(f64::total_cmp);
        floors.dedup_by(|a, b| (*a - *b).abs() < 1e-6);
        if floors.is_empty() {
            floors.push(made.floor);
        }
        let mut storeys: Vec<Acc> = vec![BTreeMap::new(); floors.len()];
        let mut top = made.top;
        let mut rooms = 0;
        for (label, m) in &made.parts {
            let mut look = self.library.draw(label, desc.seed, whose)?;
            // Glass with a texture keeps the uvs that lay it.
            let panes = (label == "glass" && !self.library.textured(&look)).then(|| {
                look.windows(WINDOWS);
                windows(m, made)
            });
            if let Some((_, n)) = &panes {
                rooms = *n;
            }
            let m = panes.as_ref().map_or(m, |(m, _)| m);
            top = m.positions.iter().fold(top, |t, p| t.max(f64::from(p[1])));
            for (k, part) in by_storey(m, &floors).iter().enumerate() {
                if !part.indices.is_empty() {
                    add_mesh(&mut storeys[k], &look, part, origin);
                }
            }
        }
        let mut children = Vec::new();
        for (k, acc) in storeys.iter().enumerate() {
            if acc.is_empty() {
                continue;
            }
            let model = format!("{id}#storey-{k}");
            self.models
                .push((model.clone(), model_glb(acc, self.materials, depth, rooms)?));
            children.push(json!({
                "name": format!("{name}/storey-{k}"),
                "model": {"$ogRef": model},
                "static": true,
                "components": {"og.Transform": {}},
            }));
            // Each storey's own reflection: its rooms see their walls, not
            // the sky outside.
            let up = floors.get(k + 1).copied().unwrap_or(made.top);
            let rooms: Vec<&b::Room> = made.rooms.iter().filter(|r| r.storey == k as u32).collect();
            if let Some((c, size)) = probe_box(&rooms, floors[k], up) {
                let p = glam::DVec3::new(c.x, (floors[k] + up) / 2.0, c.y) - origin;
                children.push(json!({
                    "name": format!("{name}/probe-{k}"),
                    "components": {
                        "og.Transform": {"position": p.as_vec3().to_array()},
                        "og.Volume": {"size": [size.x, up - floors[k], size.y], "fade": 0.2},
                        "og.ReflectionProbe": {"resolution": 128},
                    },
                }));
            }
        }
        let mut collision = made.collision.clone();
        let o = origin.as_vec3();
        for p in &mut collision.positions {
            *p = [p[0] - o.x, p[1] - o.y, p[2] - o.z];
        }
        let collision_id = format!("{id}#collision");
        self.models
            .push((collision_id.clone(), collision_glb(&collision)?));
        // Each door with a leaf an og.Door that turns, with its navmesh link
        // (the bake seals the doorway with the leaf, links its sides and
        // names itself as the door's `mesh`), used through og.Interactable,
        // its box kinematic.
        for (j, (d, l)) in leaves(made).into_iter().enumerate() {
            let door = format!("{name}/door-{j}");
            children.push(self.door(
                &door,
                l,
                swing(d),
                (desc.seed, whose),
                l.position - origin,
            )?);
        }
        let entity = json!({
            "name": name,
            "components": {
                "og.Transform": {"position": at.as_vec3().to_array()},
                "og.Collider": {"shape": "trimesh", "mesh": {"$ogRef": collision_id}},
            },
            "children": children,
        });
        Ok((entity, top))
    }

    /// The leaf `l` as og.Door `name`, its hinge's foot at `at`, which turns
    /// `swing` as it opens and has the next link.
    pub(super) fn door(
        &mut self,
        name: &str,
        l: &b::Leaf,
        swing: f64,
        (seed, whose): (u64, &str),
        at: glam::DVec3,
    ) -> Result<serde_json::Value, String> {
        let mut parts: Acc = BTreeMap::new();
        for (label, mesh) in [("leaf", &l.mesh), ("iron", &l.iron)] {
            if !mesh.indices.is_empty() {
                let look = self.library.draw(label, seed, whose)?;
                add_mesh(&mut parts, &look, mesh, glam::DVec3::ZERO);
            }
        }
        let model = self.leaf_model(&parts, self.rel.matches('/').count())?;
        self.link += 1;
        Ok(json!({
            "name": name,
            "model": {"$ogRef": model},
            "components": {
                "og.Transform": {
                    "position": at.as_vec3().to_array(),
                    "quaternion": DQuat::from_rotation_y(l.yaw).as_quat().to_array(),
                },
                "og.RigidBody": {"kind": "kinematic"},
                "og.Collider": {
                    "shape": "box",
                    "size": [l.width, l.height, l.thickness],
                    "offset": [l.width / 2.0, l.height / 2.0, 0.0],
                },
                "og.Interactable": {},
                "og.Door": {"link": self.link, "swing": swing},
            },
        }))
    }

    /// The model of a leaf's drawn parts: leaves alike (the same meshes in
    /// their own frame, the same drawn looks) share one.
    fn leaf_model(&mut self, acc: &Acc, depth: usize) -> Result<String, String> {
        let mut key = og_core::hash::StableHasher::new();
        for (m, mesh) in acc {
            key.write_str(m);
            for v in mesh.positions.iter().chain(&mesh.normals).flatten() {
                key.write_u32(v.to_bits());
            }
            for v in mesh
                .uvs
                .iter()
                .flatten()
                .chain(mesh.colors.iter().flatten())
            {
                key.write_u32(v.to_bits());
            }
        }
        let next = self.leaves.len();
        let model = self
            .leaves
            .entry(key.finish())
            .or_insert_with(|| format!("{}#leaf-{next}", self.rel))
            .clone();
        if self.leaves.len() > next {
            let materials: Vec<parse::Material> = (self.materials.iter())
                .filter(|m| acc.contains_key(&m.name))
                .map(|m| parse::Material {
                    kept: !m.form.is_life(),
                    ..m.clone()
                })
                .collect();
            self.models
                .push((model.clone(), model_glb(acc, &materials, depth, 0)?));
        }
        Ok(model)
    }
}

/// Its doors' leaves, each with its door, in the order [`Raiser`] stands
/// and links them.
pub(super) fn leaves(made: &b::Built) -> Vec<(&b::Door, &b::Leaf)> {
    (made.doors.iter())
        .filter_map(|d| Some((d, d.leaf.as_ref()?)))
        .collect()
}

/// How far a door's leaf turns as it opens: an outer one into the building,
/// an inner one into its second room.
pub(super) fn swing(d: &b::Door) -> f64 {
    if d.rooms[1] == b::OUTSIDE { 1.5 } else { -1.5 }
}

/// The furnishing groups `made` has no place for, as a warning.
pub(super) fn unplaced(whose: &str, made: &b::Built) -> Option<String> {
    let each: Vec<String> = (made.unplaced.iter())
        .map(|u| {
            format!(
                "{} of furnishing rule {} in room {} of storey {}: {}",
                u.groups, u.rule, u.room, u.storey, u.why
            )
        })
        .collect();
    (!each.is_empty()).then(|| format!("{whose} has no place for {}", each.join("; ")))
}

/// What one buildings asset expands to: its scene and its models by
/// asset id.
struct Made {
    doc: scene::Document,
    models: Vec<(String, Vec<u8>)>,
    images: BTreeMap<String, Vec<u8>>,
}

fn make(
    s: &Source,
    graph: &Graph,
    libraries: &BTreeMap<String, (Vec<parse::Material>, std::path::PathBuf)>,
    generated: &BTreeMap<std::path::PathBuf, Vec<u8>>,
    form: Form,
) -> Result<Made, String> {
    let input: BuildingsInput = s.input()?;
    let field = crate::cook::systems::terrain::get(s, &graph.outputs[&input.terrain.id].asset)?
        .surface()?;
    let settled = field.settled.as_ref().ok_or_else(|| {
        format!(
            "terrain `{}` has no plots stage: buildings fill the plots it lays",
            input.terrain.id
        )
    })?;
    let (materials, module) = libraries.get(&input.materials.id).ok_or_else(|| {
        format!(
            "`{}` is not a material library content ID",
            input.materials.id
        )
    })?;
    let rules = input
        .rules
        .iter()
        .enumerate()
        .map(|(i, r)| Rule::of(r, form).map_err(|e| format!("rule {i}: {e}")))
        .collect::<Result<Vec<_>, _>>()?;
    let rules: Vec<(usize, &Rule)> = rules.iter().enumerate().collect();
    let mut warnings = Vec::new();
    let mut raiser = Raiser::new(materials, &s.rel);
    let pieces = input.pieces.as_deref().unwrap_or_default();
    let seed = u64::from(input.seed.unwrap_or(0));
    let mut set = InstanceSet::default();
    let mut entities = Vec::new();
    let mut piece_entities = Vec::new();
    let mut stood = BTreeSet::new();
    let mut places = Vec::new();
    for (n, plot) in settled.plots.iter().enumerate() {
        let q: Vec<DVec2> = plot
            .footprint
            .iter()
            .map(|p| DVec2::new(f64::from(p.x), f64::from(p.y)))
            .collect();
        let draw = splitmix64(seed ^ splitmix64(n as u64));
        let whose = format!("plot {n}");
        places.push(Place {
            name: whose.clone(),
            footprint: q.clone(),
            sides: Vec::new(),
            joined: Vec::new(),
            slope: f64::from(plot.slope),
            seed: splitmix64(draw),
        });
        let (rule, desc, made) = match raise(
            &rules,
            &q,
            (&[], &[]),
            f64::from(plot.slope),
            draw,
            splitmix64(draw),
            &|fp| ground_under(field, fp),
        ) {
            Ok(built) => built,
            Err(why) => {
                if !why.is_empty() {
                    warnings.push(format!("{whose} stands no building: {}", why.join("; ")));
                }
                continue;
            }
        };
        stood.insert(rule);
        warnings.extend(unplaced(&whose, &made));
        let mid = desc.footprint.iter().copied().sum::<DVec2>() / desc.footprint.len() as f64;
        let (entity, _) = raiser.entity(
            &desc,
            &made,
            &format!("{}#building-{n}", s.rel),
            &format!("plot-{n}"),
            glam::DVec3::new(mid.x, made.floor, mid.y),
            &whose,
        )?;
        entities.push(entity);
        // Without `pieces` the openings stay bare holes.
        for p in made.pieces.iter().filter(|_| input.pieces.is_some()) {
            let Some(kind) = pieces.get(p.kind as usize).ok_or_else(|| {
                format!(
                    "{whose}: a piece of kind {} is not among the {} pieces",
                    p.kind,
                    pieces.len()
                )
            })?
            else {
                continue;
            };
            let q = DQuat::from_rotation_y(p.yaw);
            if kind.role == Some(ScatterRole::Entity) {
                let (model, asset) = match &kind.target {
                    ScatterTarget::Model { asset } => (true, &graph.outputs[&asset.id].asset),
                    ScatterTarget::Prefab { asset } => (false, &graph.outputs[&asset.id].asset),
                };
                piece_entities.push(json!({
                    "name": format!("plot-{n}/piece-{}", piece_entities.len()),
                    "model": model.then(|| json!({"$ogRef": asset})),
                    "prefab": (!model).then(|| json!({"$ogRef": asset})),
                    "components": {"og.Transform": {
                        "position": p.position.as_vec3().to_array(),
                        "quaternion": q.as_quat().to_array(),
                    }},
                }));
            } else {
                set.instances.push(Instance::new(
                    p.position.as_vec3(),
                    q.as_quat(),
                    Vec3::ONE,
                    p.kind as u16,
                    p.storey,
                ));
            }
        }
    }
    if entities.is_empty() {
        return Err(format!(
            "no rule builds on any of the terrain's {} plots{}",
            settled.plots.len(),
            warnings
                .iter()
                .map(|w| format!("; {w}"))
                .collect::<String>()
        ));
    }
    let places: Vec<&Place> = places.iter().collect();
    warnings.extend(
        rules
            .iter()
            .filter(|(i, _)| !stood.contains(i))
            .filter_map(|(i, r)| misfit(*i, r, &places, &|fp| ground_under(field, fp))),
    );
    let images = library_images(&s.rel, materials, module, generated)?;

    let mut doc = s
        .scene
        .as_ref()
        .ok_or("buildings needs its checked record context")?
        .as_ref()
        .clone();
    doc.warnings = warnings;
    let push = |doc: &mut scene::Document, v: serde_json::Value| {
        serde_json::from_value(v)
            .map(|e| doc.scene.entities.push(e))
            .map_err(|e| e.to_string())
    };
    for e in entities {
        push(&mut doc, e)?;
    }
    let at_origin = json!({"position": [0, 0, 0], "quaternion": [0, 0, 0, 1], "scale": [1, 1, 1]});
    let set_ref = json!({"$ogRef": format!("{}#{}", s.rel, scene::INSTANCES)});
    for (k, kind) in pieces.iter().enumerate() {
        let Some(kind) = kind else { continue };
        let role = kind.role.unwrap_or(ScatterRole::Draw);
        if role == ScatterRole::Entity || !set.instances.iter().any(|i| usize::from(i.kind) == k) {
            continue;
        }
        let ScatterTarget::Model { asset } = &kind.target else {
            return Err(format!(
                "piece {k}: a prefab's copies are entities (role entity)"
            ));
        };
        if (role == ScatterRole::Collide) != kind.collider.is_some() {
            return Err(format!(
                "piece {k}: a collider is for role collide, which needs one"
            ));
        }
        let mut components = json!({
            "og.Transform": at_origin,
            "og.GroundCover": {"instances": set_ref, "kind": k, "colorVariation": 0.0},
            "og.CoverModel": {
                "model": {"$ogRef": graph.outputs[&asset.id].asset},
                "sway": kind.sway.unwrap_or(0.0),
            },
        });
        if let Some(c) = &kind.collider {
            let mut c = scene::collider(c);
            c["instances"] = set_ref.clone();
            c["instanceKind"] = json!(k);
            components["og.Collider"] = c;
        }
        push(
            &mut doc,
            json!({"name": format!("piece-{k}"), "components": components}),
        )?;
    }
    for e in piece_entities {
        push(&mut doc, e)?;
    }
    if let Some(site) = doc.site("") {
        for (i, entity) in doc.scene.entities.iter().enumerate() {
            let path = format!("/entities/{i}");
            doc.sites.insert(path.clone(), site.clone());
            for (component, fields) in &entity.components {
                for field in fields.keys() {
                    doc.sites.insert(
                        format!("{path}/components/{component}/{field}"),
                        site.clone(),
                    );
                }
            }
        }
    }
    doc.instances = Some(std::sync::Arc::new(set.encode()));
    Ok(Made {
        doc,
        models: raiser.models,
        images,
    })
}

/// Expands every buildings asset (its scene's entities, its models as new
/// sources) once the terrains' surfaces are prepared.
pub(crate) fn expand(
    root: &Path,
    sources: &mut Vec<Source>,
    graph: &Graph,
    consumed: &mut BTreeSet<String>,
    form: Form,
) -> Result<(), String> {
    let (libraries, generated) = super::libraries(sources, form)?;
    let mut extra = Vec::new();
    for s in sources.iter_mut() {
        if s.error.is_some()
            || graph
                .nodes
                .get(&s.rel)
                .is_none_or(|n| n.entry.factory != "buildings")
        {
            continue;
        }
        match make(s, graph, &libraries, &generated, form) {
            Ok(m) => {
                if let Ok(input) = s.input::<BuildingsInput>() {
                    consumed.insert(input.materials.id);
                }
                s.scene = Some(std::sync::Arc::new(m.doc));
                extra.extend(super::models(root, m.models, m.images));
            }
            Err(e) => s.error = Some(e),
        }
    }
    sources.extend(extra);
    Ok(())
}
