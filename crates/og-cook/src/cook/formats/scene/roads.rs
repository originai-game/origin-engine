//! A scatter's `roads`: over the projected terrain's cooked surface, each
//! road its roads stages laid (`settled.roads`) swept as strips of a
//! cross-section, a material each, into one model (`<id>#roads`), and the
//! copies laid along each road into the scatter's instance set. Both go
//! through og-worldgen's spline mechanism, as og.procgen.splineRibbon and
//! splineAlong do, on the conformed ground the terrain draws.
use crate::cook::source_schemas::{
    desc::Desc,
    procedural::{ScatterRoadOn, ScatterRoads},
};
use crate::cook::systems::{district, terrain};
use og_api::wire;
use og_render_data::instances::Instance;
use og_shape::generators::Mesh;
use og_worldgen::spline::{self, Ground, Line, Ribbon, Station};
use og_worldgen::{Field, Lattice, Region};
use std::collections::BTreeMap;

/// The derived output that holds a scatter's road surfaces.
pub(crate) const ROADS: &str = "roads";

/// The terrain's heights on a lattice from its (-x, -z) corner, and the
/// metres from that corner to its centre.
struct Laid {
    lattice: Lattice,
    height: Field<f32>,
    half: [f64; 2],
    /// Each road's line in the lattice's frame, its length and bridges.
    roads: Vec<(Line, Vec<[f64; 2]>)>,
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
        Ground {
            lattice: &self.lattice,
            height: &self.height,
        }
    }
}

/// A laid road as a line through its stations, moved by `half` onto the
/// lattice; `None` under two stations.
fn line(r: &wire::TerrainRoad, half: [f64; 2]) -> Option<(Line, Vec<[f64; 2]>)> {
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
    Some((Line::from_stations(stations), bridges))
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

/// The copies `roads.along` lays along every road, about the terrain's
/// centre; `kind` checks each layer's kind against the scatter's.
pub(super) fn along(
    f: &terrain::Field,
    roads: &ScatterRoads,
    kind: &dyn Fn(u32) -> Result<(), String>,
) -> Result<Vec<Instance>, String> {
    let rules = roads.along.as_deref().unwrap_or_default();
    if rules.is_empty() {
        return Ok(Vec::new());
    }
    let laid = Laid::of(f)?;
    let mut out = Vec::new();
    for (k, Desc(a, cook)) in rules.iter().enumerate() {
        kind(a.kind)?;
        let base = og_generation::spline_along(a).map_err(|e| format!("roads.along {k}: {e}"))?;
        for (i, (line, bridges)) in laid.roads.iter().enumerate() {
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
            let placed = spline::along(line, &al, Some(laid.ground()))
                .map_err(|e| format!("roads.along {k}: {e}"))?;
            out.extend(spline::pack(&placed, [laid.half[0], 0.0, laid.half[1]]).instances);
        }
    }
    Ok(out)
}

/// A glb and the maps it names by the paths its glTF gives.
pub(super) type Surface = (Vec<u8>, BTreeMap<String, Vec<u8>>);

/// The road surfaces as a glb at `rel`, its strips' materials from
/// `materials` (a library under `module`), and the maps it names by the
/// paths its glTF gives.
pub(super) fn surface(
    f: &terrain::Field,
    roads: &ScatterRoads,
    rel: &str,
    library: &(Vec<district::parse::Material>, std::path::PathBuf),
    generated: &BTreeMap<std::path::PathBuf, Vec<u8>>,
) -> Result<Surface, String> {
    let laid = Laid::of(f)?;
    let (materials, module) = library;
    let mut acc: BTreeMap<(String, u32), Mesh> = BTreeMap::new();
    for (k, strip) in roads.strips.iter().enumerate() {
        let m = materials
            .iter()
            .find(|m| m.name == strip.material)
            .ok_or_else(|| {
                format!(
                    "roads.strips {k}: `{}` is not a material of the library (it has {})",
                    strip.material,
                    materials
                        .iter()
                        .map(|m| m.name.as_str())
                        .collect::<Vec<_>>()
                        .join(", ")
                )
            })?;
        let mut profiles = vec![strip.profile.clone()];
        if strip.mirror == Some(true) {
            profiles.push(strip.profile.iter().rev().map(|p| [-p[0], p[1]]).collect());
        }
        let on = strip.on.unwrap_or(ScatterRoadOn::All);
        let mesh = acc.entry((m.name.clone(), 0)).or_default();
        for (line, bridges) in &laid.roads {
            for [from, to] in spans(on, bridges, line.length()) {
                if to - from < 0.01 {
                    continue;
                }
                for profile in &profiles {
                    let swept = spline::ribbon(
                        line,
                        &Ribbon {
                            profile: profile.clone(),
                            u: Vec::new(),
                            u_scale: m.tile[0] as f32,
                            // A grimed material's maps repeat by tile in
                            // the glTF, over metres of v.
                            v_scale: if m.metric_height {
                                1.0
                            } else {
                                m.tile[1] as f32
                            },
                            from: from as f32,
                            to: to as f32,
                            drape: on != ScatterRoadOn::Bridge,
                            lift: strip.lift.unwrap_or(0.03),
                            follow: bridges.clone(),
                            widths: Vec::new(),
                            v: Vec::new(),
                        },
                        Some(laid.ground()),
                    )
                    .map_err(|e| format!("roads.strips {k}: {e}"))?;
                    let first = mesh.positions.len() as u32;
                    mesh.positions
                        .extend(swept.positions.as_chunks::<3>().0.iter().map(|p| {
                            [
                                (f64::from(p[0]) - laid.half[0]) as f32,
                                p[1],
                                (f64::from(p[2]) - laid.half[1]) as f32,
                            ]
                        }));
                    mesh.normals
                        .extend(swept.normals.as_chunks::<3>().0.iter().copied());
                    mesh.uvs
                        .extend(swept.uvs.as_chunks::<2>().0.iter().copied());
                    mesh.colors.resize(mesh.positions.len(), [1.0; 4]);
                    mesh.indices.extend(swept.indices.iter().map(|i| first + i));
                }
            }
        }
    }
    acc.retain(|_, m| !m.indices.is_empty());
    if acc.is_empty() {
        return Err("scatter roads: its strips laid no surface".into());
    }
    let used: Vec<&district::parse::Material> = materials
        .iter()
        .filter(|m| acc.keys().any(|(n, _)| n == &m.name))
        .collect();
    let used_owned: Vec<_> = used.iter().map(|m| (*m).clone()).collect();
    let images = district::library_images(rel, &used_owned, module, generated)?;
    let depth = rel.matches('/').count();
    let uri = |id: &str| format!("{}{id}", "../".repeat(depth));
    Ok((district::glb::write(&acc, &used, &uri)?, images))
}
