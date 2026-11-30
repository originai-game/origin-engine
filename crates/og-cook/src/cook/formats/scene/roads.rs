//! A scatter's `roads`: each road its projected terrain's roads stages
//! laid (`settled.roads`) swept as one closed solid from its own corridor
//! section ([`og_worldgen::corridor`]): every part at its top over the
//! ground the section graded under it, a material each from the scatter,
//! closed by sides and an underside hanging below the ground as skirts,
//! into one model (`<id>#roads`) and its trimesh collider
//! (`<id>#roads-collision`), a bridge's deck included; and the copies laid
//! along each road into the scatter's instances or entities. Both go
//! through og-worldgen's spline mechanism, as og.procgen.splineRibbon and
//! splineAlong do.
use crate::cook::source_schemas::{
    desc::Desc,
    procedural::{ScatterRoadOn, ScatterRoads},
};
use crate::cook::systems::{district, terrain};
use og_api::wire;
use og_shape::generators::Mesh;
use og_worldgen::corridor::Section;
use og_worldgen::ground::Ground;
use og_worldgen::spline::{self, Line, Ribbon, Station};
use og_worldgen::{Field, Lattice, Region};
use std::collections::BTreeMap;

/// The derived output that holds a scatter's road surfaces.
pub(crate) const ROADS: &str = "roads";
/// The derived output that holds their collider's mesh.
pub(crate) const ROADS_COLLISION: &str = "roads-collision";
/// Metres a road's sides and underside reach below its line: past any
/// clearance its section leaves under it, so the ground buries them and
/// they close the solid a collider and a bridge's deck need.
const UNDERSIDE: f32 = 1.0;

/// The terrain's heights on a lattice from its (-x, -z) corner, and the
/// metres from that corner to its centre.
struct Laid {
    lattice: Lattice,
    height: Field<f32>,
    half: [f64; 2],
    /// Each road's line in the lattice's frame, its bridges and section.
    roads: Vec<(Line, Vec<[f64; 2]>, Section)>,
}

impl Laid {
    fn of(f: &terrain::Field) -> Result<Laid, String> {
        let settled =
            f.settled.as_ref().filter(|t| !t.roads.is_empty()).ok_or(
                "scatter roads: the projected terrain has no roads stage that laid a road",
            )?;
        let spacing = [
            f64::from(f.size[0]) / f64::from(f.columns - 1).max(1.0),
            f64::from(f.size[1]) / f64::from(f.rows - 1).max(1.0),
        ];
        let half = [f64::from(f.size[0]) * 0.5, f64::from(f.size[1]) * 0.5];
        let region = Region {
            start: [0, 0],
            size: [f.columns, f.rows],
            halo: 0,
        };
        Ok(Laid {
            lattice: Lattice { spacing },
            height: Field {
                region,
                data: f.heights.clone(),
            },
            half,
            roads: settled.roads.iter().filter_map(|r| line(r, half)).collect(),
        })
    }

    fn ground(&self) -> Ground<'_> {
        Ground::new(&self.lattice, &self.height)
    }
}

/// A laid road as a line through its stations, moved by `half` onto the
/// lattice, with its bridges and section; `None` under two stations.
fn line(r: &wire::TerrainRoad, half: [f64; 2]) -> Option<(Line, Vec<[f64; 2]>, Section)> {
    let n = r.stations.len().min(r.distances.len());
    if n < 2 {
        return None;
    }
    let at = |i: usize| r.stations[i];
    let stations = (0..n)
        .map(|i| {
            let (a, b) = (at(i.saturating_sub(1)), at((i + 1).min(n - 1)));
            let (dx, dz) = (f64::from(b.x - a.x), f64::from(b.z - a.z));
            let len = (dx * dx + dz * dz).sqrt().max(1e-9);
            let s = at(i);
            Station {
                at: [
                    f64::from(s.x) + half[0],
                    f64::from(s.y),
                    f64::from(s.z) + half[1],
                ],
                forward: [dx / len, dz / len],
                distance: f64::from(r.distances[i]),
            }
        })
        .collect();
    let bridges = r
        .bridges
        .iter()
        .map(|b| [f64::from(b.x.min(b.y)), f64::from(b.x.max(b.y))])
        .collect();
    Some((
        Line::from_stations(stations),
        bridges,
        og_generation::corridor_section(&r.section),
    ))
}

/// The distance ranges along a road of `length` that `on` lays on.
fn spans(on: ScatterRoadOn, bridges: &[[f64; 2]], length: f64) -> Vec<[f64; 2]> {
    match on {
        ScatterRoadOn::All => vec![[0.0, length]],
        ScatterRoadOn::Bridge => bridges.to_vec(),
        ScatterRoadOn::Ground => {
            let mut sorted = bridges.to_vec();
            sorted.sort_by(|a, b| a[0].total_cmp(&b[0]));
            let (mut out, mut from) = (Vec::new(), 0.0f64);
            for [a, b] in sorted {
                if a > from {
                    out.push([from, a.min(length)]);
                }
                from = from.max(b);
            }
            if from < length {
                out.push([from, length]);
            }
            out
        }
    }
}

/// Every road's carriageway off its bridges, for a junction: how far a
/// point lies outside another road's carriageway (its section's first
/// part) or its whole section.
struct Pavement {
    /// Segments `(road, first station)` by 16 m cell.
    cells: BTreeMap<(i64, i64), Vec<(usize, usize)>>,
}

const CELL: f64 = 16.0;

/// Which band of a road [`Pavement::outside`] measures from.
#[derive(Clone, Copy)]
enum Band {
    /// Its carriageway: its section's first part.
    Carriageway,
    /// Its whole section on the ground.
    Whole,
}

impl Band {
    fn of(self, s: &Section) -> f64 {
        match self {
            Band::Carriageway => s.inner(),
            Band::Whole => s.half(),
        }
    }
}

impl Pavement {
    fn new(laid: &Laid) -> Pavement {
        let mut cells: BTreeMap<(i64, i64), Vec<(usize, usize)>> = BTreeMap::new();
        for (i, (line, bridges, section)) in laid.roads.iter().enumerate() {
            let outer = section.half();
            for k in 0..line.stations.len().saturating_sub(1) {
                let (a, b) = (&line.stations[k], &line.stations[k + 1]);
                let mid = (a.distance + b.distance) * 0.5;
                if bridges.iter().any(|r| mid >= r[0] && mid <= r[1]) {
                    continue;
                }
                let cell = |v: f64| (v / CELL).floor() as i64;
                // Every cell within a cell of the band: a point there
                // finds each segment it lies within CELL of the band of,
                // so an edge crossing the band's edge (far shorter than a
                // cell) has its distance at both ends.
                let pad = outer + CELL;
                let (x0, x1) = (a.at[0].min(b.at[0]) - pad, a.at[0].max(b.at[0]) + pad);
                let (z0, z1) = (a.at[2].min(b.at[2]) - pad, a.at[2].max(b.at[2]) + pad);
                for cx in cell(x0)..=cell(x1) {
                    for cz in cell(z0)..=cell(z1) {
                        cells.entry((cx, cz)).or_default().push((i, k));
                    }
                }
            }
        }
        Pavement { cells }
    }

    /// Metres `(x, y, z)` lies outside the `band` either side of the
    /// roads `which` admits (negative inside it; CELL, outside, when
    /// none is within a cell of it); a road more than 1.5 m above or below
    /// it is another level (a bridge over it). Inside a segment's span the
    /// distance is affine, so a triangle cut where it crosses 0 is cut
    /// along the band's edge.
    fn outside(
        &self,
        laid: &Laid,
        [x, y, z]: [f64; 3],
        band: Band,
        which: impl Fn(usize) -> bool,
    ) -> f64 {
        let key = ((x / CELL).floor() as i64, (z / CELL).floor() as i64);
        let mut best = CELL;
        for &(i, k) in self.cells.get(&key).into_iter().flatten() {
            if !which(i) {
                continue;
            }
            let (line, _, section) = &laid.roads[i];
            let radius = band.of(section);
            let (a, b) = (&line.stations[k], &line.stations[k + 1]);
            let (dx, dz) = (b.at[0] - a.at[0], b.at[2] - a.at[2]);
            let len2 = dx * dx + dz * dz;
            let t = if len2 > 0.0 {
                (((x - a.at[0]) * dx + (z - a.at[2]) * dz) / len2).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let level = a.at[1] + (b.at[1] - a.at[1]) * t;
            if (y - level).abs() >= 1.5 {
                continue;
            }
            let (px, pz) = (a.at[0] + dx * t - x, a.at[2] + dz * t - z);
            best = best.min((px * px + pz * pz).sqrt() - radius);
        }
        best
    }
}

/// `m` without what lies where `keep` (one value a vertex, linear across
/// each triangle) is below 0: each triangle cut along where it crosses 0,
/// its new points' normals and uvs between their edge's ends.
fn clip(m: &spline::Mesh, keep: &[f64]) -> spline::Mesh {
    let mut out = spline::Mesh {
        positions: m.positions.clone(),
        normals: m.normals.clone(),
        uvs: m.uvs.clone(),
        indices: Vec::new(),
    };
    let mut cut: BTreeMap<(u32, u32), u32> = BTreeMap::new();
    for t in m.indices.as_chunks::<3>().0 {
        let s = t.map(|i| keep[i as usize]);
        if s.iter().all(|&v| v >= 0.0) {
            out.indices.extend(t);
            continue;
        }
        if s.iter().all(|&v| v < 0.0) {
            continue;
        }
        let mut poly: Vec<u32> = Vec::with_capacity(4);
        for e in 0..3 {
            let (a, b) = (t[e], t[(e + 1) % 3]);
            let (sa, sb) = (s[e], s[(e + 1) % 3]);
            if sa >= 0.0 {
                poly.push(a);
            }
            if (sa >= 0.0) != (sb >= 0.0) {
                let key = (a.min(b), a.max(b));
                let at = *cut.entry(key).or_insert_with(|| {
                    let (lo, hi, sl, sh) = if a < b {
                        (a, b, sa, sb)
                    } else {
                        (b, a, sb, sa)
                    };
                    let f = (sl / (sl - sh)) as f32;
                    let (lo, hi) = (lo as usize, hi as usize);
                    let mix = |v: &mut Vec<f32>, n: usize| {
                        for c in 0..n {
                            let (p, q) = (v[lo * n + c], v[hi * n + c]);
                            v.push(p + (q - p) * f);
                        }
                    };
                    mix(&mut out.positions, 3);
                    mix(&mut out.normals, 3);
                    mix(&mut out.uvs, 2);
                    (out.positions.len() / 3 - 1) as u32
                });
                poly.push(at);
            }
        }
        for k in 1..poly.len().saturating_sub(1) {
            out.indices.extend([poly[0], poly[k], poly[k + 1]]);
        }
    }
    out
}

/// The copies `roads.along` lays along every road, about the terrain's
/// centre; `kind` checks each layer's kind against the scatter's.
pub(super) fn along<T>(
    f: &terrain::Field,
    roads: &ScatterRoads,
    kind: &dyn Fn(u32) -> Result<T, String>,
) -> Result<Vec<spline::Laid>, String> {
    let rules = roads.along.as_deref().unwrap_or_default();
    if rules.is_empty() {
        return Ok(Vec::new());
    }
    let laid = Laid::of(f)?;
    let pavement = Pavement::new(&laid);
    let mut out = Vec::new();
    for (k, Desc(a, cook)) in rules.iter().enumerate() {
        kind(a.kind)?;
        let base = og_generation::spline_along(a).map_err(|e| format!("roads.along {k}: {e}"))?;
        for (i, (line, bridges, _)) in laid.roads.iter().enumerate() {
            let mut al = base.clone();
            // Each road its own stream of the layer's seed.
            al.seed = og_core::hash::mix64(u64::from(a.seed) << 32 | i as u64) as u32;
            match cook.on.unwrap_or(ScatterRoadOn::All) {
                ScatterRoadOn::All => {}
                ScatterRoadOn::Ground => al.skip.extend(bridges),
                ScatterRoadOn::Bridge => {
                    if bridges.is_empty() {
                        continue;
                    }
                    al.skip
                        .extend(spans(ScatterRoadOn::Ground, bridges, line.length()));
                    al.on_ground = false;
                }
            }
            let mut placed = spline::along(line, &al, Some(laid.ground()))
                .map_err(|e| format!("roads.along {k}: {e}"))?;
            // None stands on another road where the two meet.
            placed.retain(|p| pavement.outside(&laid, p.at, Band::Carriageway, |j| j != i) >= 0.0);
            out.extend(placed.into_iter().map(|mut p| {
                p.at[0] -= laid.half[0];
                p.at[2] -= laid.half[1];
                p
            }));
        }
    }
    Ok(out)
}

/// The roads' glb, its collider's glb, and the maps the first names by
/// the paths its glTF gives.
pub(super) type Surface = (Vec<u8>, Vec<u8>, BTreeMap<String, Vec<u8>>);

/// The road surfaces as a glb at `rel`, each part's material from
/// `materials` (a library under `module`) by `roads.parts`, the same solid
/// as a collider's glb, and the maps it names by the paths its glTF gives.
pub(super) fn surface(
    f: &terrain::Field,
    roads: &ScatterRoads,
    rel: &str,
    library: &(Vec<district::parse::Material>, std::path::PathBuf),
    generated: &BTreeMap<std::path::PathBuf, Vec<u8>>,
) -> Result<Surface, String> {
    let laid = Laid::of(f)?;
    let pavement = Pavement::new(&laid);
    let (materials, module) = library;
    let mut acc: BTreeMap<String, Mesh> = BTreeMap::new();
    let mut collision = Mesh::default();
    // A part the scatter gives no material is not swept: the ground the
    // section graded is its surface (a path's tread, a shoulder).
    let material = |part: &str| -> Result<Option<&district::parse::Material>, String> {
        let Some(name) = roads.parts.get(part) else {
            return Ok(None);
        };
        materials.iter().find(|m| &m.name == name).map(Some).ok_or_else(|| {
            format!(
                "scatter roads.parts.{part}: `{name}` is not a material of the library (it has {})",
                materials
                    .iter()
                    .map(|m| m.name.as_str())
                    .collect::<Vec<_>>()
                    .join(", ")
            )
        })
    };
    for (i, (line, bridges, section)) in laid.roads.iter().enumerate() {
        // Off bridges the parts laid on the ground, on them the parts laid
        // on bridges: each band from where the part inside it ends.
        for bridge in [false, true] {
            let on = if bridge {
                ScatterRoadOn::Bridge
            } else {
                ScatterRoadOn::Ground
            };
            let ranges = spans(on, bridges, line.length());
            if ranges.iter().all(|[a, b]| b - a < 0.01) {
                continue;
            }
            let bands: Vec<_> = section.laid(bridge).collect();
            // The outermost part swept.
            let edge = bands
                .iter()
                .filter(|(p, _)| roads.parts.contains_key(&p.name))
                .map(|(_, b)| b[1])
                .fold(0.0, f64::max) as f32;
            for (part, [a, b]) in &bands {
                let Some(m) = material(&part.name)? else {
                    continue;
                };
                let (a, b) = (*a as f32, *b as f32);
                let [ta, tb] = part.top;
                // The part's top, either side, closed down its outer side,
                // back under it and up its inner side to a metre under the
                // line, each corner a hard edge, so the road is a solid
                // its collider and a bridge's deck share and its sides
                // hang below the ground the section graded under it. The
                // first part runs across the line as one face.
                let tops: Vec<Vec<[f32; 2]>> = if a == 0.0 {
                    vec![vec![[-b, tb], [0.0, ta], [b, tb]]]
                } else {
                    vec![vec![[-b, tb], [-a, ta]], vec![[a, ta], [b, tb]]]
                };
                let across = a == 0.0;
                for top in tops {
                    let (first, last) = (top[0], top[top.len() - 1]);
                    let mut profile = top.clone();
                    profile.extend([
                        last,
                        [last[0], -UNDERSIDE],
                        [last[0], -UNDERSIDE],
                        [first[0], -UNDERSIDE],
                        [first[0], -UNDERSIDE],
                        first,
                    ]);
                    // The section's outermost edge on the ground meets the
                    // ground: its points lie on the ground's triangles, so
                    // a verge runs into the ground instead of standing
                    // over it as a step at a grazing view.
                    let grounded: Vec<bool> = profile
                        .iter()
                        .map(|q| !bridge && (q[0].abs() - edge).abs() < 1e-4 && q[1] > -UNDERSIDE)
                        .collect();
                    let mesh = acc.entry(m.name.clone()).or_default();
                    for &[from, to] in &ranges {
                        if to - from < 0.01 {
                            continue;
                        }
                        let swept = spline::ribbon(
                            line,
                            &Ribbon {
                                profile: profile.clone(),
                                u: Vec::new(),
                                u_scale: m.tile[0] as f32,
                                // A grimed material's maps repeat by tile
                                // in the glTF, over metres of v.
                                v_scale: if m.metric_height {
                                    1.0
                                } else {
                                    m.tile[1] as f32
                                },
                                from: from as f32,
                                to: to as f32,
                                // At the road's own heights, over the
                                // ground the section graded under it:
                                // never draped on a ground drawn at 2 m.
                                drape: false,
                                grounded: grounded.clone(),
                                lift: 0.0,
                                // A bridge's deck keeps the line's heights.
                                follow: bridges.clone(),
                                widths: Vec::new(),
                                v: Vec::new(),
                            },
                            Some(laid.ground()),
                        )
                        .map_err(|e| format!("scatter roads, part `{}`: {e}", part.name))?;
                        // Where roads meet, the carriageway is one surface
                        // and the rest of the section one band round it: a
                        // later road's carriageway is cut where an earlier
                        // one's covers it, and its other parts where any
                        // other road's carriageway or an earlier road's
                        // section does, each along that edge.
                        let swept = if bridge {
                            swept
                        } else {
                            let keep: Vec<f64> = swept
                                .positions
                                .as_chunks::<3>()
                                .0
                                .iter()
                                .map(|p| {
                                    let at = p.map(f64::from);
                                    if across {
                                        pavement.outside(&laid, at, Band::Carriageway, |j| j < i)
                                    } else {
                                        pavement.outside(&laid, at, Band::Whole, |j| j < i).min(
                                            pavement
                                                .outside(&laid, at, Band::Carriageway, |j| j > i),
                                        )
                                    }
                                })
                                .collect();
                            clip(&swept, &keep)
                        };
                        let moved = swept.positions.as_chunks::<3>().0.iter().map(|p| {
                            [p[0] - laid.half[0] as f32, p[1], p[2] - laid.half[1] as f32]
                        });
                        let first = mesh.positions.len() as u32;
                        mesh.positions.extend(moved.clone());
                        mesh.normals
                            .extend(swept.normals.as_chunks::<3>().0.iter().copied());
                        mesh.uvs
                            .extend(swept.uvs.as_chunks::<2>().0.iter().copied());
                        mesh.colors.resize(mesh.positions.len(), [1.0; 4]);
                        mesh.indices.extend(swept.indices.iter().map(|i| first + i));
                        let base = collision.positions.len() as u32;
                        collision.positions.extend(moved);
                        collision
                            .indices
                            .extend(swept.indices.iter().map(|i| base + i));
                    }
                }
            }
        }
    }
    acc.retain(|_, m| !m.indices.is_empty());
    if acc.is_empty() {
        return Err("scatter roads: its roads laid no surface".into());
    }
    let used: Vec<&district::parse::Material> = materials
        .iter()
        .filter(|m| acc.contains_key(&m.name))
        .collect();
    let used_owned: Vec<_> = used.iter().map(|m| (*m).clone()).collect();
    let images = district::library_images(rel, &used_owned, module, generated)?;
    let depth = rel.matches('/').count();
    let uri = |id: &str| format!("{}{id}", "../".repeat(depth));
    Ok((
        district::glb::write(&acc, &used, &uri)?,
        district::buildings::collision_glb(&collision)?,
        images,
    ))
}
