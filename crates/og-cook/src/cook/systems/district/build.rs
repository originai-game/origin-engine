//! A district built: its plan, its streets as meshes by material, its
//! buildings (the generator's, as a buildings asset stands them) and
//! the entities that place them, cell by cell.

use std::collections::{BTreeMap, BTreeSet};

use glam::{DQuat, DVec2, DVec3};
use og_core::hash::{hash_bytes, splitmix64, splitmix64_next};
use og_shape::generators::Mesh;
use og_shape::generators::building::Ground;
use og_shape::generators::earcut::earcut;
use og_shape::generators::layout::{self, Layout, LayoutDesc, Poly, Region};

use super::buildings::{Place, Raiser, Rule, misfit, raise};
use super::fittings::Fitter;
use super::parse::{District, Material};
use super::terrain::Relief;
use super::{glb, texts};

/// What a district expands to: its scene, its cells' scenes and its
/// models, by asset id.
pub(super) struct Output {
    pub scene: crate::cook::source_schemas::world::scene::SceneInput,
    pub scenes: Vec<(
        String,
        crate::cook::source_schemas::world::scene::SceneInput,
    )>,
    pub models: Vec<(String, Vec<u8>)>,
    /// What hangs outside its buildings, as `file.model` takes them.
    pub props: Vec<(String, serde_json::Value)>,
    /// The copies of them a scene draws, by its asset id.
    pub sets: BTreeMap<String, Vec<u8>>,
    /// Lots its building rules leave empty, and why.
    pub warnings: Vec<String>,
}

/// Triangles by material.
pub(crate) type Acc = BTreeMap<String, Mesh>;

/// What one cell holds (the whole district without cells).
#[derive(Default)]
struct Cell {
    /// Its streets, pavements and yards.
    model: Acc,
    /// Its buildings' models, streamed with it.
    assets: Vec<String>,
    entities: Vec<crate::cook::source_schemas::world::scene::EntityInput>,
    top: f64,
}

/// Draws from a seed.
pub(super) struct Draw(u64);

impl Draw {
    pub(super) fn new(seed: u64, what: &str) -> Draw {
        Draw(splitmix64(seed ^ hash_bytes(what.as_bytes())))
    }

    pub(super) fn unit(&mut self) -> f64 {
        (splitmix64_next(&mut self.0) >> 11) as f64 / (1u64 << 53) as f64
    }

    /// An index by weight.
    fn pick(&mut self, weights: &[f64]) -> usize {
        let total: f64 = weights.iter().sum();
        let mut at = self.unit() * total;
        for (i, w) in weights.iter().enumerate() {
            at -= w;
            if at < 0.0 {
                return i;
            }
        }
        weights.len() - 1
    }
}

/// Each label's materials, and what a building drew for it.
pub(super) struct Library<'a> {
    materials: &'a [Material],
    by_label: BTreeMap<&'a str, Vec<usize>>,
}

impl<'a> Library<'a> {
    pub(super) fn new(materials: &'a [Material]) -> Library<'a> {
        let mut by_label: BTreeMap<&str, Vec<usize>> = BTreeMap::new();
        for (i, m) in materials.iter().enumerate() {
            for l in &m.labels {
                by_label.entry(l.as_str()).or_default().push(i);
            }
        }
        Library {
            materials,
            by_label,
        }
    }

    /// The material `seed` draws for `label`, with its colour and phase.
    pub(super) fn draw(&self, label: &str, seed: u64, whose: &str) -> Result<Look, String> {
        let Some(options) = self.by_label.get(label) else {
            return Err(format!(
                "{whose} makes parts labelled `{label}`, which no material of the library covers; it covers {}",
                self.by_label.keys().copied().collect::<Vec<_>>().join(", ")
            ));
        };
        // A building's glazing is seen through: its rooms, furnished and
        // lit, stand behind it.
        if label == "glass"
            && let Some(m) = options
                .iter()
                .map(|&i| &self.materials[i])
                .find(|m| m.fields.opacity.unwrap_or(1.0) >= 1.0)
        {
            return Err(format!(
                "{whose} glazes its openings with `{}`, which is opaque: give the library's glass materials an opacity below 1",
                m.name
            ));
        }
        let weights: Vec<f64> = options.iter().map(|&i| self.materials[i].weight).collect();
        // Keyed by the materials it chooses among, not the label: labels
        // the same materials cover (a wall and its window jambs) draw the
        // same one, so a building's brick runs into its reveals.
        let among: String = options
            .iter()
            .map(|&i| self.materials[i].name.as_str())
            .collect::<Vec<_>>()
            .join("\n");
        let mut d = Draw::new(seed, &among);
        let m = &self.materials[options[d.pick(&weights)]];
        let mut d = Draw::new(seed, &m.name);
        let value = 1.0 + m.value * (2.0 * d.unit() - 1.0);
        let warmth = m.warmth * (2.0 * d.unit() - 1.0);
        let color =
            [value * (1.0 + warmth), value, value * (1.0 - warmth)].map(|c| c.max(0.0) as f32);
        Ok(Look {
            material: m.name.clone(),
            tile: DVec2::new(m.tile[0], if m.metric_height { 1.0 } else { m.tile[1] }),
            // A wall's v is negative height: a facade's bottom row is
            // at ground level (v=1), never slid to a random storey.
            phase: DVec2::new(
                d.unit(),
                if m.metric_height {
                    0.0
                } else if m.facade {
                    1.0
                } else {
                    d.unit()
                },
            ),
            color: [color[0], color[1], color[2], 1.0],
        })
    }
}

impl Library<'_> {
    /// Whether what `look` draws has a map.
    pub(super) fn textured(&self, look: &Look) -> bool {
        let of = |m: &&Material| m.name == look.material;
        self.materials.iter().find(of).is_some_and(|m| {
            let f = &m.fields;
            let maps = [&f.map, &f.normal_map, &f.metalness_map, &f.ao_map];
            maps.iter().any(|m| m.is_some()) || m.pattern.is_some() || m.generate.is_some()
        })
    }
}

/// A part's material as one building draws it.
pub(super) struct Look {
    pub(super) material: String,
    tile: DVec2,
    phase: DVec2,
    color: [f32; 4],
}

impl Look {
    /// This, for uvs that are no metres, kept apart under its name and `mark`.
    pub(super) fn windows(&mut self, mark: &str) {
        self.material += mark;
        (self.tile, self.phase) = (DVec2::ONE, DVec2::ZERO);
    }
}

/// Appends a mesh whose uvs are in metres, as `look` draws it over the
/// mesh's own colours, moved by `-origin`.
pub(super) fn add_mesh(acc: &mut Acc, look: &Look, m: &Mesh, origin: DVec3) {
    let out = acc.entry(look.material.clone()).or_default();
    let first = out.positions.len() as u32;
    let o = origin.as_vec3();
    for (i, p) in m.positions.iter().enumerate() {
        out.positions.push([p[0] - o.x, p[1] - o.y, p[2] - o.z]);
        out.normals.push(m.normals[i]);
        let uv = m.uvs[i];
        out.uvs.push([
            (f64::from(uv[0]) / look.tile.x + look.phase.x) as f32,
            (f64::from(uv[1]) / look.tile.y + look.phase.y) as f32,
        ]);
        let own = m.colors.get(i).copied().unwrap_or([1.0; 4]);
        out.colors
            .push(std::array::from_fn(|k| look.color[k] * own[k]));
    }
    out.indices.extend(m.indices.iter().map(|i| first + i));
}

/// A planar polygon (with at most one hole) facing `n`, its uvs `uv` of
/// each corner in metres.
fn polygon(outer: &[DVec3], hole: &[DVec3], n: DVec3, uv: &dyn Fn(DVec3) -> DVec2) -> Mesh {
    let pts: Vec<DVec3> = outer.iter().chain(hole).copied().collect();
    let (a, b) = if n.y.abs() >= n.x.abs().max(n.z.abs()) {
        (0, 2)
    } else if n.x.abs() >= n.z.abs() {
        (1, 2)
    } else {
        (0, 1)
    };
    let flat: Vec<f64> = pts.iter().flat_map(|p| [p[a], p[b]]).collect();
    let holes = if hole.is_empty() {
        Vec::new()
    } else {
        vec![outer.len()]
    };
    let tris = earcut(&flat, &holes);
    let mut m = Mesh::default();
    for p in &pts {
        m.positions.push(p.as_vec3().to_array());
        m.normals.push(n.as_vec3().to_array());
        let t = uv(*p);
        m.uvs.push([t.x as f32, t.y as f32]);
    }
    for t in tris.as_chunks::<3>().0 {
        let [i, j, k] = *t;
        let face = (pts[j] - pts[i]).cross(pts[k] - pts[i]);
        let t = if face.dot(n) >= 0.0 {
            [i, j, k]
        } else {
            [i, k, j]
        };
        m.indices.extend(t.map(|x| x as u32));
    }
    m
}

/// A level mesh laid on `relief`, `lift` metres above it: cut along the
/// relief's sample grid (every piece meets its neighbours at the same
/// points, so no crack opens between them), each point at the relief's
/// height, facing up its slope; uvs as the level mesh had them.
fn drape(m: &Mesh, relief: &Relief, lift: f64) -> Mesh {
    let step = relief.spacing();
    let mut out = Mesh::default();
    for t in m.indices.as_chunks::<3>().0 {
        let p = t.map(|i| {
            let q = m.positions[i as usize];
            DVec2::new(f64::from(q[0]), f64::from(q[2]))
        });
        let uv = t.map(|i| m.uvs[i as usize]);
        let area = (p[1] - p[0]).perp_dot(p[2] - p[0]);
        if area.abs() <= 1e-12 {
            continue;
        }
        let lo = p[0].min(p[1]).min(p[2]);
        let hi = p[0].max(p[1]).max(p[2]);
        let cells = |a: f64, b: f64| (a / step).floor() as i64..=(b / step).floor() as i64;
        for cx in cells(lo.x, hi.x) {
            for cz in cells(lo.y, hi.y) {
                let (x0, z0) = (cx as f64 * step, cz as f64 * step);
                let piece = Poly::new(p.to_vec(), None)
                    .clip(DVec2::X, x0 + step, None)
                    .clip(-DVec2::X, -x0, None)
                    .clip(DVec2::Y, z0 + step, None)
                    .clip(-DVec2::Y, -z0, None)
                    .tidy();
                if piece.len() < 3 || piece.area().abs() <= 1e-9 {
                    continue;
                }
                let first = out.positions.len() as u32;
                for q in &piece.points {
                    // Barycentric in the level triangle, for its uv.
                    let w1 = (q - p[0]).perp_dot(p[2] - p[0]) / -area;
                    let w2 = (p[1] - p[0]).perp_dot(q - p[0]) / area;
                    let w0 = 1.0 - w1 - w2;
                    let [u, v] = [0, 1].map(|k| {
                        (w0 * f64::from(uv[0][k])
                            + w1 * f64::from(uv[1][k])
                            + w2 * f64::from(uv[2][k])) as f32
                    });
                    out.positions
                        .push([q.x as f32, (relief.at(*q) + lift) as f32, q.y as f32]);
                    out.normals.push(relief.normal(*q).as_vec3().to_array());
                    out.uvs.push([u, v]);
                }
                for k in 1..piece.len() as u32 - 1 {
                    let tri = [first, first + k, first + k + 1];
                    let [a, b, c] = tri.map(|i| glam::Vec3::from(out.positions[i as usize]));
                    out.indices.extend(if (b - a).cross(c - a).y >= 0.0 {
                        tri
                    } else {
                        [tri[0], tri[2], tri[1]]
                    });
                }
            }
        }
    }
    out
}

/// A level mesh at `lift`: on the relief, else as it stands at `lift`.
fn level_at(m: Mesh, relief: Option<&Relief>, lift: f64) -> Mesh {
    match relief {
        Some(r) => drape(&m, r, lift),
        None => m,
    }
}

/// The ground round `q` as a building stands on it: the heights `height`
/// gives on a lattice `step` metres apart, two samples past it.
pub(super) fn lattice(q: &[DVec2], step: f64, height: &dyn Fn(DVec2) -> f64) -> Ground {
    let lo = q.iter().fold(DVec2::INFINITY, |a, p| a.min(*p));
    let hi = q.iter().fold(DVec2::NEG_INFINITY, |a, p| a.max(*p));
    let (i0, j0) = ((lo.x / step).floor() - 2.0, (lo.y / step).floor() - 2.0);
    let (i1, j1) = ((hi.x / step).ceil() + 2.0, (hi.y / step).ceil() + 2.0);
    let (columns, rows) = ((i1 - i0) as usize + 1, (j1 - j0) as usize + 1);
    let mut heights = Vec::with_capacity(columns * rows);
    for j in 0..rows {
        for i in 0..columns {
            let p = DVec2::new(i0 + i as f64, j0 + j as f64) * step;
            heights.push(height(p) as f32);
        }
    }
    Ground {
        spacing: DVec2::splat(step),
        start: DVec2::new(i0, j0),
        columns,
        rows,
        heights,
    }
}

fn at(p: DVec2, y: f64) -> DVec3 {
    DVec3::new(p.x, y, p.y)
}

/// A level face's uvs: the world's x and z, in metres.
fn level(p: DVec3) -> DVec2 {
    DVec2::new(p.x, -p.z)
}

/// The road's ground: the region, or the roadway along the street a
/// region lines.
pub(super) fn roads(d: &District, plan: &Layout) -> Vec<Vec<DVec2>> {
    match &d.region {
        Region::Area(points) => vec![points.clone()],
        Region::Along { .. } => {
            let s = plan.streets.last().expect("the street it lines");
            let h = s.width / 2.0 + s.sidewalk;
            let p = &s.points;
            let dir = |i: usize| (p[i + 1] - p[i]).normalize();
            let mitre = |i: usize| -> DVec2 {
                if i == 0 || i == p.len() - 1 {
                    return dir(i.min(p.len() - 2)).perp();
                }
                let (a, b) = (dir(i - 1).perp(), dir(i).perp());
                let m = (a + b).normalize_or_zero();
                if m.dot(a) < 0.1 { a } else { m / m.dot(a) }
            };
            (0..p.len() - 1)
                .map(|i| {
                    let (ma, mb) = (mitre(i), mitre(i + 1));
                    vec![
                        p[i] - ma * h,
                        p[i + 1] - mb * h,
                        p[i + 1] + mb * h,
                        p[i] + ma * h,
                    ]
                })
                .collect()
        }
    }
}

/// A turn about +y by `a` radians, by og-core's own sine so the text is
/// the same on every host.
fn yaw(a: f64) -> DQuat {
    let (s, c) = og_core::math::double::sin_cos(a / 2.0);
    DQuat::from_xyzw(0.0, s, 0.0, c)
}

/// The yaw that turns +z (a model's front) to `f` (in x and z).
fn yaw_z(f: DVec2) -> DQuat {
    yaw(og_core::math::double::atan2(f.x, f.y))
}

/// District `d`'s plan: its streets, blocks, lots and prop sites.
pub(super) fn plan(d: &District) -> Result<Layout, String> {
    layout::layout(&LayoutDesc {
        seed: d.seed,
        region: d.region.clone(),
        grid: d.grid.clone(),
        streets: d.streets.clone(),
        lots: d.lots.clone(),
        props: d.props.iter().map(|p| p.desc.clone()).collect(),
    })
}

/// Builds district `d` (at content ID `rel`) to its `plan` with its checked
/// material library, on `relief`, the ground its terrain's streets left.
pub(super) fn build(
    rel: &str,
    d: &District,
    plan: &Layout,
    materials: &[Material],
    relief: Option<&Relief>,
) -> Result<Output, String> {
    let library = Library::new(materials);
    // The relief under a point, else level at 0.
    let relief_at = |p: DVec2| relief.map_or(0.0, |r| r.at(p));
    // The streets' surface stands their section's clearance over the
    // ground their corridors levelled.
    let depth = d
        .terrain
        .as_ref()
        .filter(|_| relief.is_some())
        .map_or(0.0, |t| f64::from(t.section.clearance));
    let surface = |p: DVec2| relief_at(p) + depth;
    for (i, r) in d.buildings.rules.iter().enumerate() {
        if let Some(n) = &r.street
            && !plan.streets.iter().any(|s| &s.name == n)
        {
            return Err(format!(
                "building rule {i} names street `{n}`, which the district does not have"
            ));
        }
    }
    // Cells over the plan's ground: (i, j) from its least corner.
    let ground: Vec<DVec2> = roads(d, plan).into_iter().flatten().collect();
    let lo = ground
        .iter()
        .fold(DVec2::splat(f64::INFINITY), |a, p| a.min(*p));
    let size = d.cells.as_ref().map(|c| c.size);
    let cell_of = |p: DVec2| -> (i64, i64) {
        size.map_or((0, 0), |s| {
            (
                ((p.x - lo.x) / s).floor() as i64,
                ((p.y - lo.y) / s).floor() as i64,
            )
        })
    };
    let centre = |c: (i64, i64)| -> DVec3 {
        size.map_or(DVec3::ZERO, |s| {
            DVec3::new(
                lo.x + (c.0 as f64 + 0.5) * s,
                0.0,
                lo.y + (c.1 as f64 + 0.5) * s,
            )
        })
    };
    let scene_of = |c: (i64, i64)| match size {
        None => rel.to_string(),
        Some(_) => format!("{rel}#cell-{}-{}", c.0, c.1),
    };
    let mut cells: BTreeMap<(i64, i64), Cell> = BTreeMap::new();
    let kerb = d.kerb;
    let street_look = |label: &str| library.draw(label, d.seed, "the streets");

    // The roads, cut along the cells: the road's ground less its blocks,
    // which draw their own pavement and yards.
    for road in super::terrain::roadway(d, plan) {
        let pieces: Vec<((i64, i64), Vec<DVec2>)> = match size {
            None => vec![((0, 0), road)],
            Some(s) => {
                let (rlo, rhi) = road.iter().fold(
                    (DVec2::splat(f64::INFINITY), DVec2::splat(f64::NEG_INFINITY)),
                    |(a, b), p| (a.min(*p), b.max(*p)),
                );
                let (c0, c1) = (cell_of(rlo), cell_of(rhi));
                let mut out = Vec::new();
                for i in c0.0..=c1.0 {
                    for j in c0.1..=c1.1 {
                        let x0 = lo.x + i as f64 * s;
                        let z0 = lo.y + j as f64 * s;
                        let p = Poly::new(road.clone(), None)
                            .clip(DVec2::X, x0 + s, None)
                            .clip(-DVec2::X, -x0, None)
                            .clip(DVec2::Y, z0 + s, None)
                            .clip(-DVec2::Y, -z0, None)
                            .tidy();
                        if p.len() >= 3 && p.area().abs() > 1e-9 {
                            out.push(((i, j), p.points));
                        }
                    }
                }
                out
            }
        };
        for (c, poly) in pieces {
            let look = street_look("road")?;
            let pts: Vec<DVec3> = poly.iter().map(|p| at(*p, 0.0)).collect();
            let m = level_at(polygon(&pts, &[], DVec3::Y, &level), relief, depth);
            add_mesh(&mut cells.entry(c).or_default().model, &look, &m, centre(c));
        }
    }

    // Each block's pavement, its ground and its kerbs.
    for block in &plan.blocks {
        let mid = block.poly.points.iter().copied().sum::<DVec2>() / block.poly.len() as f64;
        let c = cell_of(mid);
        let acc = &mut cells.entry(c).or_default().model;
        let pave: Vec<DVec3> = block.pavement.iter().map(|p| at(*p, kerb)).collect();
        let own: Vec<DVec3> = block.yard.iter().map(|p| at(*p, kerb)).collect();
        if block.pavement != block.yard {
            add_mesh(
                acc,
                &street_look("pavement")?,
                &level_at(polygon(&pave, &own, DVec3::Y, &level), relief, depth + kerb),
                centre(c),
            );
        }
        // On relief its yards are the terrain's own ground.
        if relief.is_none() {
            add_mesh(
                acc,
                &street_look("ground")?,
                &polygon(&own, &[], DVec3::Y, &level),
                centre(c),
            );
        }
        // A face up each ring's edges from `bottom` to the pavement's top,
        // facing `side` (1 out of the ring's left, -1 into it). On relief
        // it is cut where the pavement's drape is cut, so its top meets it.
        let mut edge =
            |ring: &[DVec2], side: f64, bottom: &dyn Fn(DVec2) -> f64| -> Result<(), String> {
                let look = street_look("kerb")?;
                let n = ring.len();
                for i in 0..n {
                    let (p, q) = (ring[i], ring[(i + 1) % n]);
                    let e = (q - p).normalize();
                    let out = DVec3::new(e.y, 0.0, -e.x) * side;
                    let len = p.distance(q);
                    let mut cuts = vec![0.0, 1.0];
                    if let Some(r) = relief {
                        let step = r.spacing();
                        for k in 0..2 {
                            let (a, b) = (p[k].min(q[k]), p[k].max(q[k]));
                            let mut g = (a / step).ceil() * step;
                            while g < b {
                                cuts.push((g - p[k]) / (q[k] - p[k]));
                                g += step;
                            }
                        }
                        cuts.sort_by(f64::total_cmp);
                        cuts.dedup_by(|a, b| (*a - *b).abs() < 1e-9);
                    }
                    for w in cuts.windows(2) {
                        let (a, b) = (p + (q - p) * w[0], p + (q - p) * w[1]);
                        let (ta, tb) = (surface(a) + kerb, surface(b) + kerb);
                        let quad = [at(a, bottom(a)), at(b, bottom(b)), at(b, tb), at(a, ta)];
                        let m = polygon(&quad, &[], out, &|x: DVec3| {
                            let foot = DVec2::new(x.x, x.z);
                            DVec2::new((foot - p).dot(e) % (len + 1.0), -(x.y - surface(foot)))
                        });
                        add_mesh(acc, &look, &m, centre(c));
                    }
                }
                Ok(())
            };
        // The kerb: from the roadway up to the pavement.
        if kerb > 0.0 {
            edge(&block.pavement, 1.0, &surface)?;
        }
        // On relief the pavement stands its section's depth and the kerb
        // over the yards, which are the terrain's own ground: an edging
        // face down its back to that ground (sunk a little into it), facing
        // the lots, so no step is left open at the lot line.
        if relief.is_some() && block.pavement != block.yard && depth + kerb > 0.0 {
            let inward = if block.poly.area() > 0.0 { -1.0 } else { 1.0 };
            edge(&block.yard, inward, &|p| relief_at(p) - 0.05)?;
        }
    }

    // Each lot's building, or none: the rules naming its street (or none)
    // take it as a buildings asset's take a plot (a lot is level), on the
    // ground under it: the relief, else level with the pavement.
    let b = &d.buildings;
    let mut raiser = Raiser::new(materials, rel);
    let ground = |q: &[DVec2]| match relief {
        Some(r) => lattice(q, r.spacing(), &|p| r.at(p)),
        None => lattice(q, 1.0, &|_| kerb),
    };
    let mut pieces = 0usize;
    let mut fitter = b.fittings.as_ref().map(|f| Fitter::new(f, rel));
    let mut warnings = Vec::new();
    let mut stood = BTreeSet::new();
    let mut places: Vec<(usize, Place)> = Vec::new();
    for (k, lot) in plan.lots.iter().enumerate() {
        let mut draw = Draw::new(lot.seed, "building");
        if b.rules.is_empty() || draw.unit() >= b.density {
            continue;
        }
        let street = &plan.streets[lot.street].name;
        let fits: Vec<(usize, &Rule)> = b
            .rules
            .iter()
            .enumerate()
            .filter(|(_, r)| r.street.as_ref().is_none_or(|s| s == street))
            .map(|(i, r)| (i, &r.rule))
            .collect();
        places.push((
            lot.street,
            Place {
                name: format!("lot {k}"),
                footprint: lot.footprint.clone(),
                sides: lot.sides.clone(),
                joined: lot.joined.clone(),
                slope: 0.0,
                seed: lot.seed,
            },
        ));
        let (q, sides) = (&lot.footprint, (&lot.sides[..], &lot.joined[..]));
        let (rule, desc, made) = match raise(&fits, q, sides, 0.0, draw.0, lot.seed, &ground) {
            Ok(built) => built,
            Err(why) => {
                if !why.is_empty() {
                    warnings.push(format!("lot {k} stands no building: {}", why.join("; ")));
                }
                continue;
            }
        };
        stood.insert(rule);
        let mid = lot.footprint.iter().copied().sum::<DVec2>() / lot.footprint.len() as f64;
        let c = cell_of(mid);
        let o = centre(c);
        let foot = desc.footprint.iter().copied().sum::<DVec2>() / desc.footprint.len() as f64;
        let whose = format!("lot {k}");
        warnings.extend(super::buildings::unplaced(&whose, &made));
        let first = raiser.models.len();
        let (entity, top) = raiser.entity(
            &desc,
            &made,
            &format!("{rel}#building-{k}"),
            &format!("{rel}/building-{k}"),
            DVec3::new(foot.x, made.floor, foot.y) - o,
            &whose,
        )?;
        let cell = cells.entry(c).or_default();
        cell.assets.extend(
            raiser.models[first..]
                .iter()
                .map(|(id, _)| id.clone())
                .filter(|id| id.starts_with(&format!("{rel}#building-"))),
        );
        cell.entities
            .push(serde_json::from_value(entity).map_err(|e| e.to_string())?);
        cell.top = cell.top.max(top);
        // Without `pieces` the openings stay bare holes.
        for p in made.pieces.iter().filter(|_| b.pieces.is_some()) {
            let kinds = b.pieces.as_deref().unwrap_or_default();
            let Some(model) = kinds.get(p.kind as usize).ok_or_else(|| {
                format!(
                    "{whose}: a piece of kind {} is not among the {} pieces",
                    p.kind,
                    kinds.len()
                )
            })?
            else {
                continue;
            };
            cell.entities.push(texts::placed(
                &format!("{rel}/piece-{pieces}"),
                model,
                p.position - o,
                yaw(p.yaw),
                None,
            ));
            pieces += 1;
        }
        if let Some(f) = &mut fitter {
            f.stand(desc, made, lot, c);
        }
    }

    let mut props = Vec::new();
    let mut sets = BTreeMap::new();
    if let Some(mut f) = fitter {
        f.hang_all(&|p| surface(p) + kerb)?;
        for (c, hung) in &f.hung {
            let scene = scene_of(*c);
            let (entities, set) = f.entities(hung, &scene, centre(*c))?;
            cells.entry(*c).or_default().entities.extend(entities);
            sets.insert(scene, set.encode());
        }
        props = f.models.into_iter().map(|k| (k.id, k.input)).collect();
    }

    for (i, r) in b.rules.iter().enumerate() {
        if stood.contains(&i) {
            continue;
        }
        let theirs: Vec<&Place> = places
            .iter()
            .filter(|(s, _)| {
                r.street
                    .as_ref()
                    .is_none_or(|n| n == &plan.streets[*s].name)
            })
            .map(|(_, p)| p)
            .collect();
        warnings.extend(misfit(i, &r.rule, &theirs, &ground));
    }

    // Each prop where the plan stands it.
    for (n, s) in plan.sites.iter().enumerate() {
        let prop = &d.props[s.prop];
        let c = cell_of(s.position);
        let p = at(s.position, kerb + surface(s.position)) - centre(c);
        let cell = cells.entry(c).or_default();
        let name = format!("{rel}/{}-{n}", prop.desc.name);
        cell.entities.push(texts::placed(
            &name,
            &prop.model,
            p,
            yaw_z(s.facing),
            prop.collider.as_ref(),
        ));
    }

    // The models, the cells' scenes and the district's.
    let dir_depth = rel.matches('/').count();
    let uri = |id: &str| format!("{}{id}", "../".repeat(dir_depth));
    let mut out = Output {
        scene: Default::default(),
        scenes: Vec::new(),
        models: Vec::new(),
        props,
        sets,
        warnings,
    };
    let mut placed = Vec::new();
    let group = format!("district-{:08x}", hash_bytes(rel.as_bytes()) as u32);
    for (c, cell) in &cells {
        let base = scene_of(*c);
        let mut entities = Vec::new();
        let mut ids = Vec::new();
        if !cell.model.is_empty() {
            let id = format!("{base}#model");
            let mats: Vec<&Material> = materials
                .iter()
                .filter(|m| cell.model.contains_key(&m.name))
                .collect();
            out.models
                .push((id.clone(), glb::write(&cell.model, &mats, &uri)?));
            // Entity names are game-visible, independent of blob IDs.
            entities.push(texts::placed(
                &format!("{base}/model"),
                &id,
                DVec3::ZERO,
                DQuat::IDENTITY,
                None,
            ));
            ids.push(id);
        }
        ids.extend(cell.assets.iter().cloned());
        entities.extend(cell.entities.iter().cloned());
        match (&d.cells, size) {
            (Some(cells_desc), Some(s)) => {
                let scene_id = base.clone();
                let stream = format!("{group}-{}-{}", c.0, c.1);
                out.scenes.push((
                    scene_id.clone(),
                    texts::scene(&scene_id, d.hlod.as_ref(), Some((&stream, &ids)), &entities),
                ));
                placed.push(texts::cell(
                    &base,
                    &scene_id,
                    (centre(*c), DQuat::IDENTITY),
                    DVec3::new(s, 2.0 * (cell.top + 10.0), s),
                    cells_desc.load,
                ));
            }
            _ => placed.extend(entities),
        }
    }
    let hlod = if d.cells.is_some() {
        None
    } else {
        d.hlod.as_ref()
    };
    out.scene = texts::scene(rel, hlod, None, &placed);
    out.models.extend(raiser.models);
    Ok(out)
}
