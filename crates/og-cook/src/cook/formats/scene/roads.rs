//! A scatter's `roads`: each road its projected terrain's roads stages
//! laid (`settled.roads`) swept as one closed solid from its own corridor
//! section ([`og_worldgen::pavement`]), a material a part from the scatter,
//! into one model (`<id>#roads`) and its trimesh collider
//! (`<id>#roads-collision`), a bridge's deck included; and the copies laid
//! along each road into the scatter's instances or entities, through
//! og-worldgen's spline mechanism, as og.procgen.splineAlong does.
use crate::cook::source_schemas::{
    desc::Desc,
    procedural::{ScatterRoadOn, ScatterRoads},
};
use crate::cook::systems::{district, terrain};
use og_api::wire;
use og_shape::generators::Mesh;
use og_worldgen::ground::Ground;
use og_worldgen::pavement::{Band, Pavement, Road};
use og_worldgen::spline;
use og_worldgen::tracks::{Rut, beside_ruts};
use og_worldgen::{Field, Lattice, Region};
use std::collections::BTreeMap;

/// The derived output that holds a scatter's road surfaces.
pub(crate) const ROADS: &str = "roads";
/// The derived output that holds their collider's mesh.
pub(crate) const ROADS_COLLISION: &str = "roads-collision";
/// The terrain's [`heights`] with the roads over them.
struct Laid {
    lattice: Lattice,
    height: Field<f32>,
    half: [f64; 2],
    /// The roads in the lattice's frame.
    pavement: Pavement,
    /// How each lays its bridges in stone.
    stone: Vec<Option<wire::StoneBridgeDesc>>,
}

/// The terrain's heights on a lattice from its (-x, -z) corner, and the
/// metres from that corner to its centre.
pub(super) fn heights(f: &terrain::Field) -> (Lattice, Field<f32>, [f64; 2]) {
    let spacing = [
        f64::from(f.size[0]) / f64::from(f.columns - 1).max(1.0),
        f64::from(f.size[1]) / f64::from(f.rows - 1).max(1.0),
    ];
    let height = Field {
        region: Region {
            start: [0, 0],
            size: [f.columns, f.rows],
            halo: 0,
        },
        data: f.heights.clone(),
    };
    let half = [f64::from(f.size[0]) * 0.5, f64::from(f.size[1]) * 0.5];
    (Lattice { spacing }, height, half)
}

impl Laid {
    fn of(f: &terrain::Field) -> Result<Laid, String> {
        let settled =
            f.settled.as_ref().filter(|t| !t.roads.is_empty()).ok_or(
                "scatter roads: the projected terrain has no roads stage that laid a road",
            )?;
        let (lattice, height, half) = heights(f);
        Ok(Laid {
            lattice,
            height,
            half,
            pavement: Pavement::new(
                (settled.roads.iter())
                    .map(|r| line(r, half))
                    .collect::<Result<_, _>>()?,
            ),
            stone: (settled.roads.iter())
                .map(|r| r.stone_bridge.clone())
                .collect(),
        })
    }

    fn ground(&self) -> Ground<'_> {
        Ground::new(&self.lattice, &self.height)
    }
}

/// A laid road as a line through its stations, moved by `half` onto the
/// lattice, with its bridges and section.
pub(in crate::cook) fn line(r: &wire::TerrainRoad, half: [f64; 2]) -> Result<Road, String> {
    let n = r.stations.len().min(r.distances.len());
    let stations: Vec<[f64; 4]> = (r.stations[..n].iter().zip(&r.distances))
        .map(|(s, &d)| {
            [
                f64::from(s.x) + half[0],
                f64::from(s.y),
                f64::from(s.z) + half[1],
                f64::from(d),
            ]
        })
        .collect();
    let bridges = r
        .bridges
        .iter()
        .map(|b| [f64::from(b.x.min(b.y)), f64::from(b.x.max(b.y))])
        .collect();
    let section = og_generation::corridor_section(&r.section);
    let vary = og_generation::corridor_vary(&r.vary);
    let lies: Vec<_> = (r.lies.iter().zip(&r.beside))
        .map(|(l, b)| [l.x, l.y, b.x, b.y])
        .collect();
    let mut road = Road::new(&stations, bridges, section, &vary, &lies)
        .ok_or("scatter roads: a road has two stations or more")?;
    if let Some(d) = &r.stone_bridge {
        road.works = Some(og_generation::stone_works(d, &road)?);
    }
    Ok(road)
}

/// Metres from each of the terrain's samples to the edge of the nearest road,
/// 16 at the most; none without a road.
pub(super) fn beside(f: &terrain::Field) -> Result<Option<Field<f32>>, String> {
    if f.settled.as_ref().is_none_or(|t| t.roads.is_empty()) {
        return Ok(None);
    }
    let laid = Laid::of(f)?;
    Ok(Some(Field::from_fn(laid.height.region, |c, r| {
        let at = laid.lattice.position([c as i64, r as i64]);
        laid.pavement.beside(at) as f32
    })))
}

/// Wheel ruts by their edges, from the terrain's corner, and the metres from
/// each of its samples to the nearest.
pub(super) type Ruts = (Vec<Rut>, Field<f32>);

/// The wheel ruts of the terrain's roads; none without a road.
pub(super) fn ruts(f: &terrain::Field) -> Result<Option<Ruts>, String> {
    if f.settled.as_ref().is_none_or(|t| t.roads.is_empty()) {
        return Ok(None);
    }
    let laid = Laid::of(f)?;
    let ruts = laid.pavement.ruts();
    let beside = beside_ruts(&ruts, &laid.lattice, laid.height.region);
    Ok(Some((ruts, beside)))
}

/// The copies `roads.along` lays along every road, about the terrain's
/// centre; `kind` checks each layer's kind against the scatter's.
pub(super) fn along(
    f: &terrain::Field,
    roads: &ScatterRoads,
    kind: &dyn Fn(u32) -> Result<(), String>,
) -> Result<Vec<spline::Laid>, String> {
    let rules = roads.along.as_deref().unwrap_or_default();
    if rules.is_empty() {
        return Ok(Vec::new());
    }
    let laid = Laid::of(f)?;
    let pavement = &laid.pavement;
    let mut out = Vec::new();
    for (k, Desc(a, cook)) in rules.iter().enumerate() {
        kind(a.kind)?;
        for (key, v) in [("bend", cook.bend), ("drop", cook.drop)] {
            if v.is_some_and(|v| !v.is_finite() || v < 0.0) {
                return Err(format!("roads.along {k}: {key} must be 0 or more"));
            }
        }
        let base = og_generation::spline_along(a).map_err(|e| format!("roads.along {k}: {e}"))?;
        for (i, road) in pavement.roads().iter().enumerate() {
            let Road { line, bridges, .. } = road;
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
                    al.skip.extend(road.spans(false, [0.0, line.length()]));
                    al.on_ground = false;
                }
            }
            let keep = |d: f64, offset: f64| {
                let side = if offset < 0.0 { -1.0 } else { 1.0 };
                let outside = |radius: f32| line.turn(d) * side * f64::from(radius) <= -1.0;
                let falls = |drop: f32| {
                    let s = line.at(d);
                    let out = side * (road.reach(d)[usize::from(side > 0.0)] + 3.0);
                    let [x, z] = [0, 1].map(|a| s.at[a * 2] + s.right()[a] * out);
                    (laid.ground().at(x, z))
                        .is_some_and(|g| s.at[1] - f64::from(g.height) >= f64::from(drop))
                };
                cook.bend.is_none_or(outside) && cook.drop.is_none_or(falls)
            };
            let mut placed = spline::along(line, &al, Some(laid.ground()), &keep)
                .map_err(|e| format!("roads.along {k}: {e}"))?;
            // None stands on another road where the two meet.
            placed.retain(|p| pavement.outside(p.at, Band::Carriageway, |j| j != i) >= 0.0);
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
    let pavement = &laid.pavement;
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
    for (i, road) in pavement.roads().iter().enumerate() {
        for (part, _) in [false, true].into_iter().flat_map(|b| road.section.laid(b)) {
            material(&part.name)?;
        }
        // The metres a material's texture covers across and along; a grimed
        // material's maps repeat by tile in the glTF, over metres of v.
        let tile = |part: &str| {
            let m = material(part).ok()??;
            let along = if m.metric_height {
                1.0
            } else {
                m.tile[1] as f32
            };
            Some([m.tile[0] as f32, along])
        };
        let swept = pavement
            .sweep(i, [0.0, road.line.length()], laid.ground(), &tile)
            .map_err(|e| format!("scatter roads: {e}"))?;
        for (part, swept) in swept {
            let Some(m) = material(&part)? else {
                continue;
            };
            let mesh = acc.entry(m.name.clone()).or_default();
            let moved = swept
                .positions
                .as_chunks::<3>()
                .0
                .iter()
                .map(|p| [p[0] - laid.half[0] as f32, p[1], p[2] - laid.half[1] as f32]);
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
        let Some(d) = &laid.stone[i] else {
            continue;
        };
        if !road.bridges.is_empty() && material("stone")?.is_none() {
            return Err(
                "scatter roads.parts.stone: the roads' bridges are laid in stone; name its material"
                    .into(),
            );
        }
        for &bridge in &road.bridges {
            let made = og_generation::stone_bridge(d, road, bridge, laid.ground(), laid.half)
                .map_err(|e| format!("scatter roads: road {i}'s bridge: {e}"))?;
            for (part, mut stones) in [
                ("stone", made.stones),
                ("break", made.breaks),
                ("mortar", made.core),
            ] {
                let (Some(m), Some([across, along])) = (material(part)?, tile(part)) else {
                    continue;
                };
                for uv in &mut stones.uvs {
                    *uv = [uv[0] / across, uv[1] / along];
                }
                stones.colors.resize(stones.positions.len(), [1.0; 4]);
                let mesh = acc.entry(m.name.clone()).or_default();
                let first = mesh.positions.len() as u32;
                mesh.positions.extend(stones.positions);
                mesh.normals.extend(stones.normals);
                mesh.uvs.extend(stones.uvs);
                mesh.colors.extend(stones.colors);
                mesh.indices
                    .extend(stones.indices.iter().map(|i| first + i));
            }
            let base = collision.positions.len() as u32;
            collision.positions.extend(made.collision.positions);
            (collision.indices).extend(made.collision.indices.iter().map(|i| base + i));
        }
    }
    acc.retain(|_, m| !m.indices.is_empty());
    if acc.is_empty() {
        let bridges: usize = pavement.roads().iter().map(|r| r.bridges.len()).sum();
        return Err(format!(
            "scatter roads: its {} road(s) laid no surface: none has a part named {} (a stone bridge's `stone`, `break` and `mortar` need a bridge, and they have {bridges}; `og preview terrain` lists each road's crossings)",
            pavement.roads().len(),
            (roads.parts.keys()).cloned().collect::<Vec<_>>().join(", "),
        ));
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
