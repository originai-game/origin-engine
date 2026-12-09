//! Persisted world semantics (a terrain's `<id>#semantics`, `cooked/<id>.semantics.ogb`,
//! `og.WorldSemantics`): zero-copy binary tables of settlements/POIs, road networks
//! (including bridges/fords), building plots, interior/cave portals, cave volumes and
//! biome grids, in the terrain's frame (metres about its centre).
//!
//! Seam X-13: owned strictly by `og-bundle` with zero dependency on `og-worldgen`.
//! Seam 5: supplies deterministic read-only facts to both `og.terrain.semantics.*`
//! and `og-probe`'s `world_semantics` RPC.

use super::*;
use og_blob::{Blob, BlobWriter, StringPool};

/// [`WorldSiteRow::kind`] values.
pub mod site_kind {
    pub const SETTLEMENT: u32 = 0;
    pub const OUTPOST: u32 = 1;
    pub const LANDMARK: u32 = 2;
    pub const CAVE_MOUTH: u32 = 3;
}

/// [`WorldRoadRow::flags`] bits.
pub mod road_flag {
    pub const HAS_BRIDGE: u32 = 1 << 0;
    pub const HAS_FORD: u32 = 1 << 1;
    pub const PAVED: u32 = 1 << 2;
}

/// [`WorldRoadStationRow::crossing`] values.
pub mod crossing_kind {
    pub const GROUND: u32 = 0;
    pub const FORD: u32 = 1;
    pub const BRIDGE: u32 = 2;
}

/// [`WorldPlotRow::flags`] bits.
pub mod plot_flag {
    pub const OCCUPIED: u32 = 1 << 0;
    pub const LEVELLED: u32 = 1 << 1;
}

/// [`WorldPortalRow::owner_kind`] values.
pub mod portal_owner {
    pub const PLOT_BUILDING: u32 = 0;
    pub const CAVE_VOLUME: u32 = 1;
    pub const BRIDGE_END: u32 = 2;
}

/// [`WorldVolumeRow::kind`] values.
pub mod volume_kind {
    pub const TUNNEL: u32 = 0;
    pub const CAVE: u32 = 1;
    pub const ARCH: u32 = 2;
}

row!(
    /// Root metadata of `og.WorldSemantics`.
    WorldSemanticsMeta, "og.WorldSemantics" {
        seed_lo: u32,
        seed_hi: u32,
        world_size_x: f32,
        world_size_z: f32,
        min_x: f32,
        min_y: f32,
        min_z: f32,
        max_x: f32,
        max_y: f32,
        max_z: f32,
        cell_size: f32,
        cells_x: u32,
        cells_z: u32,
        site_count: u32,
        road_count: u32,
        road_station_count: u32,
        plot_count: u32,
        portal_count: u32,
        volume_count: u32,
        biome_cols: u32,
        biome_rows: u32,
        sea_level: f32,
        has_sea: u32,
    }
);

row!(
    /// One settlement, outpost, landmark or cave mouth POI (32 bytes Pod).
    WorldSiteRow, "og.WorldSite" {
        id: u32,
        name_offset: u32,
        name_len: u32,
        kind: u32,
        x: f32,
        y: f32,
        z: f32,
        radius: f32,
        score: f32,
    }
);

row!(
    /// One road segment referencing a contiguous slice of `road_stations` (28 bytes Pod).
    WorldRoadRow, "og.WorldRoad" {
        id: u32,
        from_site: u32,
        to_site: u32,
        station_first: u32,
        station_count: u32,
        width: f32,
        flags: u32,
    }
);
const _: () = assert!(std::mem::size_of::<WorldRoadRow>() == 28);

row!(
    /// One sample along a road centreline (20 bytes Pod).
    WorldRoadStationRow, "og.WorldRoadStation" {
        x: f32,
        y: f32,
        z: f32,
        distance: f32,
        crossing: u32,
    }
);
const _: () = assert!(std::mem::size_of::<WorldRoadStationRow>() == 20);

row!(
    /// One building plot (68 bytes Pod): counter-clockwise quad footprint where
    /// `(x0, z0) -> (x1, z1)` faces its road.
    WorldPlotRow, "og.WorldPlot" {
        id: u32,
        site_id: u32,
        road_id: u32,
        building_entity_offset: u32,
        building_entity_len: u32,
        x0: f32,
        z0: f32,
        x1: f32,
        z1: f32,
        x2: f32,
        z2: f32,
        x3: f32,
        z3: f32,
        height: f32,
        low: f32,
        high: f32,
        slope_deg: f32,
        flags: u32,
    }
);

row!(
    /// One building doorway, cave entrance or bridge end portal (48 bytes Pod).
    WorldPortalRow, "og.WorldPortal" {
        id: u32,
        owner_kind: u32,
        owner_id: u32,
        x: f32,
        y: f32,
        z: f32,
        dir_x: f32,
        dir_y: f32,
        dir_z: f32,
        width: f32,
        height: f32,
        flags: u32,
    }
);
const _: () = assert!(std::mem::size_of::<WorldPortalRow>() == 48);

row!(
    /// One carved cave, tunnel or arch volume envelope (44 bytes Pod).
    WorldVolumeRow, "og.WorldVolume" {
        id: u32,
        name_offset: u32,
        name_len: u32,
        kind: u32,
        min_x: f32,
        min_y: f32,
        min_z: f32,
        max_x: f32,
        max_y: f32,
        max_z: f32,
        flags: u32,
    }
);
const _: () = assert!(std::mem::size_of::<WorldVolumeRow>() == 44);

/// The persisted world semantics blob (`og.WorldSemantics`).
pub struct WorldSemantics;
impl BlobKind for WorldSemantics {
    const NAME: &'static str = "og.WorldSemantics";
    fn schemas() -> Vec<Schema> {
        vec![
            WorldSemanticsMeta::schema(),
            WorldSiteRow::schema(),
            WorldRoadRow::schema(),
            WorldRoadStationRow::schema(),
            WorldPlotRow::schema(),
            WorldPortalRow::schema(),
            WorldVolumeRow::schema(),
        ]
    }
}

/// Owned, deterministic runtime representation of `og.WorldSemantics`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CookedWorldSemantics {
    pub meta: WorldSemanticsMeta,
    pub sites: Vec<WorldSiteRow>,
    pub roads: Vec<WorldRoadRow>,
    pub road_stations: Vec<WorldRoadStationRow>,
    pub plots: Vec<WorldPlotRow>,
    pub portals: Vec<WorldPortalRow>,
    pub volumes: Vec<WorldVolumeRow>,
    /// Row-major `biome_cols * biome_rows` biome ID grid (u16 per cell).
    pub biomes: Vec<u16>,
    /// Biome ID -> canonical biome name table.
    pub biome_names: Vec<String>,
    /// UTF-8 string pool referenced by site/plot/volume rows.
    pub strings: Vec<u8>,
}

/// Seam 5 read-only spatial filter for `world_semantics`.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorldSemanticsNear {
    pub center: [f32; 3],
    pub radius: f32,
}

/// Seam 5 query parameters `ProbeRequest::WorldSemantics`.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorldSemanticsParams {
    pub kind: Option<Vec<String>>,
    pub near: Option<WorldSemanticsNear>,
    pub limit: Option<u32>,
}

/// Axis-aligned bounds in Seam 5 camelCase JSON.
#[derive(Clone, Copy, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorldBoundsFact {
    pub min: [f32; 3],
    pub max: [f32; 3],
}

/// One objective feature entry in `WorldSemanticsFact`.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorldSemanticsFeature {
    pub id: String,
    pub kind: String,
    pub name: String,
    pub position: [f32; 3],
    pub bounds: WorldBoundsFact,
    pub tags: Vec<String>,
    pub links: Vec<String>,
}

/// Seam 5 `world_semantics` response payload.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorldSemanticsFact {
    pub terrain_id: String,
    pub seed: u64,
    pub bounds: WorldBoundsFact,
    pub features: Vec<WorldSemanticsFeature>,
}

mod queries;
#[cfg(test)]
mod tests;
