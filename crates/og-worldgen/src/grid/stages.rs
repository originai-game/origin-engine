//! The 2D generators as graph stages: each descriptor is its stage, and
//! each stage names its kernel, hashes its parameters and wraps the
//! kernel's grid as layers over the region the graph gives it. Grid
//! coordinates in tables count from the region's first haloed sample.

use super::{Caves, Overlap, RoomGraph, caves, overlap, room_graph};
use crate::graph::{Context, Layer, Reach, Stage, Table};
use crate::region::{Field, Region};
use og_core::hash::StableHasher;
use og_core::procgen::{Wfc, wfc};

/// The haloed grid of `region` as a region without a halo, for kernels
/// that fill every cell they are given.
fn whole(region: Region) -> Region {
    let h = i64::from(region.halo);
    Region {
        start: [region.start[0] - h, region.start[1] - h],
        size: [region.columns() as u32, region.rows() as u32],
        halo: 0,
    }
}

fn table(columns: &[&str], data: Vec<u32>) -> Layer {
    Layer::Table(Table {
        columns: columns.iter().map(|c| c.to_string()).collect(),
        data,
    })
}

/// Caves over the samples: 1 wall, 0 open. A sample depends on its lattice
/// index alone, so the stage reaches nothing and tiles join exactly.
impl Stage for Caves {
    fn kind(&self) -> &'static str {
        "caves"
    }
    fn reads(&self) -> &'static [&'static str] {
        &[]
    }
    fn writes(&self) -> &'static [&'static str] {
        &["cells"]
    }
    fn params(&self, h: &mut StableHasher) {
        h.write_u32(self.seed);
        h.write_u32(self.fill.to_bits());
        h.write_u32(self.steps);
        h.write_u32(self.birth);
        h.write_u32(self.survive);
    }
    fn run(&self, cx: &Context, _: &[&Layer]) -> Result<Vec<Layer>, String> {
        let cells = caves(whole(cx.region), self);
        Ok(vec![Layer::U8(Field {
            region: cx.region,
            data: cells.data,
        })])
    }
}

/// A room graph over the region's whole haloed grid (its `width` and
/// `height` are the region's): `cells` as [`super::RoomLayout::cells`],
/// tables `rooms` (prefab, x, y, width, height), `doors` (edge, x, y, lock)
/// and `order` (node), and `solvable` 1 or 0.
impl Stage for RoomGraph {
    fn kind(&self) -> &'static str {
        "room-graph"
    }
    fn reads(&self) -> &'static [&'static str] {
        &[]
    }
    fn writes(&self) -> &'static [&'static str] {
        &["cells", "rooms", "doors", "order", "solvable"]
    }
    fn reach(&self) -> Reach {
        Reach::Global
    }
    fn params(&self, h: &mut StableHasher) {
        h.write_u32(self.seed);
        h.write_u32(self.prefabs.len() as u32);
        for p in &self.prefabs {
            h.write_u32(p.width);
            h.write_u32(p.height);
            h.write(&p.cells);
            h.write_u32(p.weight.to_bits());
        }
        h.write_u32(self.nodes.len() as u32);
        for n in &self.nodes {
            h.write_u32(n.len() as u32);
            n.iter().for_each(|&p| h.write_u32(p));
        }
        h.write_u32(self.edges.len() as u32);
        for e in &self.edges {
            [e.a, e.b, e.lock].into_iter().for_each(|v| h.write_u32(v));
        }
        h.write_u32(self.keys.len() as u32);
        for &(key, node) in &self.keys {
            h.write_u32(key);
            h.write_u32(node);
        }
        [
            self.start,
            self.gap[0],
            self.gap[1],
            self.padding,
            self.attempts,
        ]
        .into_iter()
        .for_each(|v| h.write_u32(v));
    }
    fn run(&self, cx: &Context, _: &[&Layer]) -> Result<Vec<Layer>, String> {
        let grid = whole(cx.region);
        let out = room_graph(&RoomGraph {
            width: grid.size[0],
            height: grid.size[1],
            ..self.clone()
        })
        .map_err(|e| e.reason().to_string())?;
        Ok(vec![
            Layer::U8(Field {
                region: cx.region,
                data: out.cells,
            }),
            table(
                &["prefab", "x", "y", "width", "height"],
                out.rooms
                    .iter()
                    .flat_map(|r| [r.prefab, r.x, r.y, r.width, r.height])
                    .collect(),
            ),
            table(
                &["edge", "x", "y", "lock"],
                out.doors
                    .iter()
                    .flat_map(|d| [d.edge, d.x, d.y, d.lock])
                    .collect(),
            ),
            table(&["node"], out.order),
            Layer::Number(f64::from(u8::from(out.solvable))),
        ])
    }
}

/// The overlapping model over the region's whole haloed grid (its `width`
/// and `height` are the region's): `values`, one per sample.
impl Stage for Overlap {
    fn kind(&self) -> &'static str {
        "wfc-overlap"
    }
    fn reads(&self) -> &'static [&'static str] {
        &[]
    }
    fn writes(&self) -> &'static [&'static str] {
        &["values"]
    }
    fn reach(&self) -> Reach {
        Reach::Global
    }
    fn params(&self, h: &mut StableHasher) {
        h.write_u32(self.seed);
        h.write_u32(self.sample.len() as u32);
        self.sample.iter().for_each(|&v| h.write_u32(v));
        [
            self.sample_width,
            self.sample_height,
            self.n,
            self.symmetry,
            u32::from(self.periodic_sample),
            u32::from(self.wrap),
            self.attempts,
            self.chunk,
        ]
        .into_iter()
        .for_each(|v| h.write_u32(v));
        h.write_u32(self.fixed.len() as u32);
        for &(x, y, v) in &self.fixed {
            [x, y, v].into_iter().for_each(|v| h.write_u32(v));
        }
    }
    fn run(&self, cx: &Context, _: &[&Layer]) -> Result<Vec<Layer>, String> {
        let grid = whole(cx.region);
        let out = overlap(&Overlap {
            width: grid.size[0],
            height: grid.size[1],
            ..self.clone()
        })
        .map_err(|e| e.reason().to_string())?;
        Ok(vec![Layer::U32(Field {
            region: cx.region,
            data: out.values,
        })])
    }
}

/// The simple tiled model over the region's whole haloed grid (its `width`
/// and `height` are the region's; `allowed` must then cover that grid):
/// `tiles` and `rotations`, one per sample.
impl Stage for Wfc {
    fn kind(&self) -> &'static str {
        "wfc"
    }
    fn reads(&self) -> &'static [&'static str] {
        &[]
    }
    fn writes(&self) -> &'static [&'static str] {
        &["tiles", "rotations"]
    }
    fn reach(&self) -> Reach {
        Reach::Global
    }
    fn params(&self, h: &mut StableHasher) {
        h.write_u32(self.seed);
        h.write_u32(self.tiles.len() as u32);
        for t in &self.tiles {
            h.write_u32(t.weight.to_bits());
            t.sockets.iter().for_each(|&s| h.write_u32(s));
            h.write_u32(u32::from(t.rotations));
        }
        h.write_u32(self.fixed.len() as u32);
        for &(x, y, t, r) in &self.fixed {
            [x, y, t, r].into_iter().for_each(|v| h.write_u32(v));
        }
        h.write_u32(self.allowed.len() as u32);
        for domain in &self.allowed {
            h.write_u32(domain.len() as u32);
            domain.iter().for_each(|&t| h.write_u32(t));
        }
        [u32::from(self.wrap), self.attempts, self.chunk]
            .into_iter()
            .for_each(|v| h.write_u32(v));
    }
    fn run(&self, cx: &Context, _: &[&Layer]) -> Result<Vec<Layer>, String> {
        let grid = whole(cx.region);
        let out = wfc(&Wfc {
            width: grid.size[0],
            height: grid.size[1],
            ..self.clone()
        })
        .map_err(|e| e.reason().to_string())?;
        Ok(vec![
            Layer::U32(Field {
                region: cx.region,
                data: out.tiles,
            }),
            Layer::U8(Field {
                region: cx.region,
                data: out.rotations.into_iter().map(|r| r as u8).collect(),
            }),
        ])
    }
}
