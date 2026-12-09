//! A generated terrain's `<id>#semantics` (`og.WorldSemantics`): the sites,
//! roads and plots its roads and plots stages laid (its cooked surface's
//! `settled`, what og.procgen.heightmap answers for the same desc), in the
//! terrain's frame, for og.terrain.sites, roads, plots and their queries.

use super::{CookError, Exec, Field, Job, Planned, Relief, Source, get};
use crate::format::{
    self, CookedWorldSemantics, WorldPlotRow, WorldRoadRow, WorldRoadStationRow,
    WorldSemanticsMeta, WorldSiteRow, crossing_kind, plot_flag, road_flag, site_kind,
};
use glam::DVec2;
use og_api::wire;

/// Whether a generation lays a settlement: only a roads stage chooses sites
/// and lays roads, and plots stages lay plots along them.
pub(super) fn lays(d: &wire::TerrainDesc) -> bool {
    d.stages
        .iter()
        .any(|s| matches!(s, wire::TerrainStage::Roads(_)))
}

/// The world semantics of a surface `d` generated: rows in the order its
/// stages laid them, ids their indices (a plot's `site` and `road` name them).
pub(super) fn of(d: &wire::TerrainDesc, field: &Field) -> CookedWorldSemantics {
    let (laid_sites, laid_roads, laid_plots) = match &field.settled {
        Some(t) => (&t.sites[..], &t.roads[..], &t.plots[..]),
        None => (&[][..], &[][..], &[][..]),
    };
    let half = [field.size[0] * 0.5, field.size[1] * 0.5];
    let (lo, hi) = field
        .heights
        .iter()
        .fold((f32::INFINITY, f32::NEG_INFINITY), |(lo, hi), &h| {
            (lo.min(h), hi.max(h))
        });
    let (seed_lo, seed_hi) = format::split_u64(u64::from(d.seed));
    let sea = field.generated.and_then(|(sea, _)| sea);
    let meta = WorldSemanticsMeta {
        seed_lo,
        seed_hi,
        world_size_x: field.size[0],
        world_size_z: field.size[1],
        min_x: -half[0],
        min_y: lo,
        min_z: -half[1],
        max_x: half[0],
        max_y: hi,
        max_z: half[1],
        // Its height-field cells.
        cell_size: field.size[0] / (field.columns.max(2) - 1) as f32,
        cells_x: field.columns.saturating_sub(1),
        cells_z: field.rows.saturating_sub(1),
        sea_level: sea.unwrap_or(0.0),
        has_sea: u32::from(sea.is_some()),
        ..Default::default()
    };

    let ground = Relief::of(field);
    let sites = laid_sites
        .iter()
        .enumerate()
        .map(|(i, s)| {
            let (x, z) = (s.position.x, s.position.y);
            // To the farthest corner of its plots.
            let radius = laid_plots
                .iter()
                .filter(|p| p.site as usize == i)
                .flat_map(|p| &p.footprint)
                .map(|c| (c.x - x).hypot(c.y - z))
                .fold(0.0f32, f32::max);
            WorldSiteRow {
                id: i as u32,
                kind: site_kind::SETTLEMENT,
                x,
                y: ground.at(DVec2::new(f64::from(x), f64::from(z))) as f32,
                z,
                radius,
                score: s.score,
                ..Default::default()
            }
        })
        .collect();

    let mut roads = Vec::with_capacity(laid_roads.len());
    let mut road_stations = Vec::new();
    for (i, r) in laid_roads.iter().enumerate() {
        let first = road_stations.len() as u32;
        for (p, &distance) in r.stations.iter().zip(&r.distances) {
            road_stations.push(WorldRoadStationRow {
                x: p.x,
                y: p.y,
                z: p.z,
                distance,
                crossing: if r.bridges.iter().any(|b| distance >= b.x && distance <= b.y) {
                    crossing_kind::BRIDGE
                } else if r.fords.iter().any(|f| distance >= f.x && distance <= f.y) {
                    crossing_kind::FORD
                } else {
                    crossing_kind::GROUND
                },
            });
        }
        let mut flags = 0;
        if !r.bridges.is_empty() {
            flags |= road_flag::HAS_BRIDGE;
        }
        if !r.fords.is_empty() {
            flags |= road_flag::HAS_FORD;
        }
        roads.push(WorldRoadRow {
            id: i as u32,
            // The generation records no site a road joins.
            from_site: format::NONE,
            to_site: format::NONE,
            station_first: first,
            station_count: road_stations.len() as u32 - first,
            width: (og_generation::corridor_section(&r.section).half() * 2.0) as f32,
            flags,
        });
    }

    // Each plot is levelled when every plots stage levels its plots.
    let mut plots_stages = d.stages.iter().filter_map(|s| match s {
        wire::TerrainStage::Plots(p) => Some(p.level),
        _ => None,
    });
    let levelled = plots_stages
        .next()
        .is_some_and(|l| l && plots_stages.all(|l| l));
    let plots = laid_plots
        .iter()
        .enumerate()
        .map(|(i, p)| {
            let c = |k: usize| p.footprint.get(k).copied().unwrap_or_default();
            let [a, b, e, f] = [c(0), c(1), c(2), c(3)];
            WorldPlotRow {
                id: i as u32,
                site_id: p.site,
                road_id: p.road,
                building_entity_offset: 0,
                building_entity_len: 0,
                x0: a.x,
                z0: a.y,
                x1: b.x,
                z1: b.y,
                x2: e.x,
                z2: e.y,
                x3: f.x,
                z3: f.y,
                height: p.height,
                low: p.min_height,
                high: p.max_height,
                slope_deg: p.slope,
                flags: if levelled { plot_flag::LEVELLED } else { 0 },
            }
        })
        .collect();

    CookedWorldSemantics {
        meta,
        sites,
        roads,
        road_stations,
        plots,
        ..Default::default()
    }
}

/// A generated terrain's `#semantics` output, read from its cooked surface.
pub(super) struct SemanticsJob<'a>(pub &'a Source);

impl Job for SemanticsJob<'_> {
    fn cook(&self, p: &Planned, _: &Exec) -> Result<(Vec<u8>, Vec<String>), CookError> {
        let prepared = get(self.0, &self.0.rel).map_err(CookError)?;
        let d = prepared
            .doc
            .generate
            .as_ref()
            .ok_or_else(|| CookError("world semantics of an ungenerated terrain".into()))?;
        let field = prepared.surface().map_err(CookError)?;
        let sem = of(d, field);
        let note = format!(
            "world semantics: {} site(s), {} road(s) of {} station(s), {} plot(s)",
            sem.sites.len(),
            sem.roads.len(),
            sem.road_stations.len(),
            sem.plots.len()
        );
        Ok((sem.to_blob(p.stamp), vec![note]))
    }

    fn action(&self) -> crate::cook::ActionKey {
        crate::cook::ActionKey::source(self.0, false)
    }
}
