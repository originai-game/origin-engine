//! Deterministic read-only queries over persisted `og.WorldSemantics` attached
//! to a loaded terrain (`og.terrain.{sites,nearestSite,roads,nearestRoad,plots,plotAt,portals,biomeAt}`)
//! plus Seam 5 `world_semantics_facts` for `og-probe`.

use super::{LoadedTerrain, index_of};
use crate::engine::{Engine, engine};
use crate::host::wire::{
    self, WorldBiomeInfo, WorldPlotInfo, WorldPortalInfo, WorldRoadInfo, WorldRoadMatch,
    WorldRoadStationInfo, WorldSemanticsFilter, WorldSiteInfo,
};
use glam::{Vec2, Vec3};
use og_bundle::format::{
    CookedWorldSemantics, WorldPlotRow, WorldPortalRow, WorldRoadRow, WorldRoadStationRow,
    WorldSemanticsFact, WorldSemanticsParams, WorldSiteRow, crossing_kind, plot_flag, portal_owner,
    road_flag, site_kind,
};
use std::sync::Arc;

fn site_kind_name(k: u32) -> &'static str {
    match k {
        site_kind::SETTLEMENT => "settlement",
        site_kind::OUTPOST => "outpost",
        site_kind::CAVE_MOUTH => "cave_mouth",
        _ => "landmark",
    }
}

fn parse_site_kind(s: &str) -> Option<u32> {
    match s {
        "settlement" | "town" => Some(site_kind::SETTLEMENT),
        "outpost" => Some(site_kind::OUTPOST),
        "landmark" | "poi" => Some(site_kind::LANDMARK),
        "cave_mouth" | "cave" => Some(site_kind::CAVE_MOUTH),
        _ => None,
    }
}

fn crossing_name(c: u32) -> &'static str {
    match c {
        crossing_kind::FORD => "ford",
        crossing_kind::BRIDGE => "bridge",
        _ => "ground",
    }
}

fn portal_owner_name(k: u32) -> &'static str {
    match k {
        portal_owner::CAVE_VOLUME => "cave_volume",
        portal_owner::BRIDGE_END => "bridge_end",
        _ => "plot_building",
    }
}

fn parse_portal_owner(s: &str) -> Option<u32> {
    match s {
        "plot_building" | "building" | "plot" => Some(portal_owner::PLOT_BUILDING),
        "cave_volume" | "cave" => Some(portal_owner::CAVE_VOLUME),
        "bridge_end" | "bridge" => Some(portal_owner::BRIDGE_END),
        _ => None,
    }
}

fn site_to_wire(sem: &CookedWorldSemantics, row: &WorldSiteRow, distance: f32) -> WorldSiteInfo {
    WorldSiteInfo {
        id: row.id,
        name: sem.str_at(row.name_offset, row.name_len).to_string(),
        kind: site_kind_name(row.kind).to_string(),
        position: Vec3::new(row.x, row.y, row.z),
        radius: row.radius,
        score: row.score,
        distance,
    }
}

fn station_to_wire(st: WorldRoadStationRow) -> WorldRoadStationInfo {
    WorldRoadStationInfo {
        position: Vec3::new(st.x, st.y, st.z),
        distance: st.distance,
        crossing: crossing_name(st.crossing).to_string(),
    }
}

fn road_to_wire(sem: &CookedWorldSemantics, row: &WorldRoadRow) -> WorldRoadInfo {
    let stations = sem
        .stations_of(row)
        .iter()
        .copied()
        .map(station_to_wire)
        .collect();
    WorldRoadInfo {
        id: row.id,
        from_site: row.from_site,
        to_site: row.to_site,
        width: row.width,
        paved: (row.flags & road_flag::PAVED) != 0,
        has_bridge: (row.flags & road_flag::HAS_BRIDGE) != 0,
        has_ford: (row.flags & road_flag::HAS_FORD) != 0,
        stations,
    }
}

fn plot_to_wire(sem: &CookedWorldSemantics, row: &WorldPlotRow) -> WorldPlotInfo {
    WorldPlotInfo {
        id: row.id,
        site_id: row.site_id,
        road_id: row.road_id,
        building: sem
            .str_at(row.building_entity_offset, row.building_entity_len)
            .to_string(),
        corners: vec![
            Vec2::new(row.x0, row.z0),
            Vec2::new(row.x1, row.z1),
            Vec2::new(row.x2, row.z2),
            Vec2::new(row.x3, row.z3),
        ],
        height: row.height,
        low: row.low,
        high: row.high,
        slope_deg: row.slope_deg,
        occupied: (row.flags & plot_flag::OCCUPIED) != 0,
        levelled: (row.flags & plot_flag::LEVELLED) != 0,
    }
}

fn portal_to_wire(row: &WorldPortalRow) -> WorldPortalInfo {
    WorldPortalInfo {
        id: row.id,
        owner_kind: portal_owner_name(row.owner_kind).to_string(),
        owner_id: row.owner_id,
        position: Vec3::new(row.x, row.y, row.z),
        direction: Vec3::new(row.dir_x, row.dir_y, row.dir_z),
        width: row.width,
        height: row.height,
    }
}

fn decode_filter(filter: Option<&[u8]>) -> Result<Option<WorldSemanticsFilter>, String> {
    match filter {
        None => Ok(None),
        Some([]) => Ok(None),
        Some(_) => wire::decode::<Option<WorldSemanticsFilter>>(filter, "filter"),
    }
}

fn with_semantics<R>(
    world: u32,
    data: f64,
    f: impl FnOnce(Option<&CookedWorldSemantics>) -> R,
) -> Result<R, String> {
    let eng = engine(world)?;
    let i = index_of(&eng, data)?;
    let rs = eng.render.borrow();
    let t: &LoadedTerrain = &rs.terrain.loaded[i];
    Ok(f(t.semantics.as_deref()))
}

/// Loads optional persisted `<terrain_id>#semantics` (`og.WorldSemantics`) if present in the bundle.
pub(super) fn load_optional_semantics(
    eng: &Engine,
    terrain_id: &str,
) -> Option<Arc<CookedWorldSemantics>> {
    let sem_id = og_bundle::format::world_semantics_id(terrain_id);
    let assets = eng.assets.borrow();
    let (bytes, bundle) = assets.blob(&sem_id).ok()?;
    bundle
        .world_semantics(&sem_id, bytes.bytes())
        .ok()
        .map(Arc::new)
}

/// Its roads as lines over the ground, cut where a bridge carries them.
pub(super) fn ground_roads(sem: &CookedWorldSemantics) -> Arc<[og_render::TerrainRoad]> {
    use og_bundle::format::world_semantics::crossing_kind::BRIDGE;
    let runs = sem.roads.iter().flat_map(|r| {
        sem.stations_of(r)
            .split(|s| s.crossing == BRIDGE)
            .filter(|run| run.len() > 1)
            .map(|run| og_render::TerrainRoad {
                width: r.width,
                line: run.iter().map(|s| glam::Vec2::new(s.x, s.z)).collect(),
            })
    });
    runs.collect()
}

/// Seam 5 read-only helper for `og-probe` `world_semantics` RPC (wired in).
#[allow(dead_code)]
pub(crate) fn world_semantics_facts(
    eng: &Engine,
    terrain_id: Option<&str>,
    params: &WorldSemanticsParams,
) -> Option<WorldSemanticsFact> {
    let rs = eng.render.borrow();
    let (id, idx) = match terrain_id {
        Some(id) => {
            let norm = og_bundle::runtime::asset_id(id);
            let idx = *rs.terrain.by_id.get(norm)?;
            (norm.to_string(), idx)
        }
        None => {
            let (id, &idx) = rs.terrain.by_id.iter().find(|&(_, &idx)| {
                rs.terrain
                    .loaded
                    .get(idx)
                    .is_some_and(|t| t.semantics.is_some())
            })?;
            (id.clone(), idx)
        }
    };
    let sem = rs.terrain.loaded.get(idx)?.semantics.as_deref()?;
    Some(sem.query_facts(&id, params))
}

pub fn og_terrain_sites(
    world: u32,
    data: f64,
    filter: Option<&[u8]>,
) -> Result<Vec<WorldSiteInfo>, String> {
    let f = decode_filter(filter)?;
    let kind = f
        .as_ref()
        .filter(|fl| !fl.kind.is_empty())
        .and_then(|fl| parse_site_kind(&fl.kind));
    with_semantics(world, data, |sem| {
        let Some(sem) = sem else {
            return Vec::new();
        };
        sem.sites(kind)
            .into_iter()
            .map(|r| site_to_wire(sem, r, 0.0))
            .collect()
    })
}

pub fn og_terrain_nearest_site(
    world: u32,
    data: f64,
    x: f32,
    z: f32,
) -> Result<Option<WorldSiteInfo>, String> {
    with_semantics(world, data, |sem| {
        let sem = sem?;
        let (row, dist) = sem.nearest_site(x, z)?;
        Some(site_to_wire(sem, row, dist))
    })
}

pub fn og_terrain_roads(
    world: u32,
    data: f64,
    filter: Option<&[u8]>,
) -> Result<Vec<WorldRoadInfo>, String> {
    let f = decode_filter(filter)?;
    let mut required_flags = 0u32;
    if let Some(fl) = &f {
        if fl.paved_only {
            required_flags |= road_flag::PAVED;
        }
        if fl.bridges_only {
            required_flags |= road_flag::HAS_BRIDGE;
        }
        if fl.fords_only {
            required_flags |= road_flag::HAS_FORD;
        }
    }
    with_semantics(world, data, |sem| {
        let Some(sem) = sem else {
            return Vec::new();
        };
        sem.roads(required_flags)
            .into_iter()
            .map(|r| road_to_wire(sem, r))
            .collect()
    })
}

pub fn og_terrain_nearest_road(
    world: u32,
    data: f64,
    x: f32,
    z: f32,
) -> Result<Option<WorldRoadMatch>, String> {
    with_semantics(world, data, |sem| {
        let sem = sem?;
        let (road, station, distance) = sem.nearest_road(x, z)?;
        Some(WorldRoadMatch {
            road: road_to_wire(sem, road),
            station: station_to_wire(station),
            distance,
        })
    })
}

pub fn og_terrain_plots(
    world: u32,
    data: f64,
    filter: Option<&[u8]>,
) -> Result<Vec<WorldPlotInfo>, String> {
    let f = decode_filter(filter)?;
    let site_id = f
        .as_ref()
        .and_then(|fl| (fl.site_id >= 0).then_some(fl.site_id as u32));
    with_semantics(world, data, |sem| {
        let Some(sem) = sem else {
            return Vec::new();
        };
        sem.plots(site_id)
            .into_iter()
            .map(|r| plot_to_wire(sem, r))
            .collect()
    })
}

pub fn og_terrain_plot_at(
    world: u32,
    data: f64,
    x: f32,
    z: f32,
) -> Result<Option<WorldPlotInfo>, String> {
    with_semantics(world, data, |sem| {
        let sem = sem?;
        let row = sem.plot_at(x, z)?;
        Some(plot_to_wire(sem, row))
    })
}

pub fn og_terrain_portals(
    world: u32,
    data: f64,
    filter: Option<&[u8]>,
) -> Result<Vec<WorldPortalInfo>, String> {
    let f = decode_filter(filter)?;
    let owner_kind = f
        .as_ref()
        .filter(|fl| !fl.kind.is_empty())
        .and_then(|fl| parse_portal_owner(&fl.kind));
    let owner_id = f
        .as_ref()
        .and_then(|fl| (fl.owner_id >= 0).then_some(fl.owner_id as u32));
    with_semantics(world, data, |sem| {
        let Some(sem) = sem else {
            return Vec::new();
        };
        sem.portals(owner_kind, owner_id)
            .into_iter()
            .map(portal_to_wire)
            .collect()
    })
}

pub fn og_terrain_biome_at(
    world: u32,
    data: f64,
    x: f32,
    z: f32,
) -> Result<Option<WorldBiomeInfo>, String> {
    with_semantics(world, data, |sem| {
        let sem = sem?;
        let (id, name) = sem.biome_at(x, z)?;
        Some(WorldBiomeInfo {
            id: id as u32,
            name: name.to_string(),
        })
    })
}
