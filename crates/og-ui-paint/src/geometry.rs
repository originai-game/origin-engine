//! Copy-on-write UI paint geometry (`Arc<PaintGeometry>`) paired with lightweight
//! per-frame motion tables (`PaintTables`), enabling O(1) zero-quad-clone `retable()`.

use og_draw::paint::{
    ColorMatrix, IDENTITY, Paint, PaintEffect, PaintGradient, PaintGroup, PaintQuad, PaintRound,
    PaintStop,
};
use std::sync::Arc;

/// Immutable geometry tables produced on a full `repaint()` and shared via `Arc`
/// across retained and drawn frames during transform/opacity-only `retable()` frames.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PaintGeometry {
    pub quads: Vec<PaintQuad>,
    pub groups: Vec<PaintGroup>,
    pub gradients: Vec<PaintGradient>,
    pub stops: Vec<PaintStop>,
    pub filters: Vec<ColorMatrix>,
    pub rounds: Vec<PaintRound>,
    pub effects: Vec<PaintEffect>,
    pub points: Vec<[f32; 2]>,
    pub serial: u64,
}

impl PaintGeometry {
    /// Empties every vector while retaining allocated capacities for reuse via `Arc::make_mut`.
    pub fn clear(&mut self) {
        self.quads.clear();
        self.groups.clear();
        self.gradients.clear();
        self.stops.clear();
        self.filters.clear();
        self.rounds.clear();
        self.effects.clear();
        self.points.clear();
    }

    pub fn is_empty(&self) -> bool {
        self.quads.is_empty()
    }

    /// Extracts the geometry portion of a flat [`Paint`] arena.
    pub fn from_paint(paint: &Paint) -> Self {
        Self {
            quads: paint.quads.clone(),
            groups: paint.groups.clone(),
            gradients: paint.gradients.clone(),
            stops: paint.stops.clone(),
            filters: paint.filters.clone(),
            rounds: paint.rounds.clone(),
            effects: paint.effects.clone(),
            points: paint.points.clone(),
            serial: paint.same_quads_as.unwrap_or(paint.serial),
        }
    }
}

/// Lightweight mutable tables rewritten on every animation frame (typically < 4 KiB).
#[derive(Clone, Debug, PartialEq)]
pub struct PaintTables {
    pub transforms: Vec<[f32; 8]>,
    pub alphas: Vec<f32>,
    pub generation: u64,
    pub serial: u64,
    pub same_quads_as: Option<u64>,
}

impl Default for PaintTables {
    fn default() -> Self {
        Self {
            transforms: vec![IDENTITY],
            alphas: vec![1.0],
            generation: 0,
            serial: 0,
            same_quads_as: None,
        }
    }
}

impl PaintTables {
    pub fn clear(&mut self) {
        self.transforms.clear();
        self.transforms.push(IDENTITY);
        self.alphas.clear();
        self.alphas.push(1.0);
    }

    pub fn from_paint(paint: &Paint) -> Self {
        Self {
            transforms: paint.transforms.clone(),
            alphas: paint.alphas.clone(),
            generation: paint.generation,
            serial: paint.serial,
            same_quads_as: paint.same_quads_as,
        }
    }
}

/// Shared-geometry paint payload: `retable()` clones only `Arc<PaintGeometry>`
/// (atomic refcount bump, zero `PaintQuad` copies) and replaces `tables`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SharedPaint {
    pub width: f32,
    pub height: f32,
    pub time: f32,
    pub geometry: Arc<PaintGeometry>,
    pub tables: PaintTables,
}

impl SharedPaint {
    /// Produces a retabled frame sharing the exact same `Arc<PaintGeometry>` allocation.
    pub fn retable(&self, tables: PaintTables) -> Self {
        Self {
            width: self.width,
            height: self.height,
            time: self.time,
            geometry: Arc::clone(&self.geometry),
            tables,
        }
    }

    /// Wraps a flat [`Paint`] arena into a [`SharedPaint`].
    pub fn from_paint(paint: &Paint) -> Self {
        Self {
            width: paint.width,
            height: paint.height,
            time: paint.time,
            geometry: Arc::new(PaintGeometry::from_paint(paint)),
            tables: PaintTables::from_paint(paint),
        }
    }

    /// Materializes a flat [`Paint`] arena when interoperating with legacy flat-arena consumers.
    pub fn to_paint(&self) -> Paint {
        let g = &*self.geometry;
        Paint {
            width: self.width,
            height: self.height,
            time: self.time,
            quads: g.quads.clone(),
            gradients: g.gradients.clone(),
            stops: g.stops.clone(),
            filters: g.filters.clone(),
            rounds: g.rounds.clone(),
            groups: g.groups.clone(),
            effects: g.effects.clone(),
            transforms: self.tables.transforms.clone(),
            points: g.points.clone(),
            alphas: self.tables.alphas.clone(),
            generation: self.tables.generation,
            serial: self.tables.serial,
            same_quads_as: self.tables.same_quads_as,
        }
    }

    /// True if `self` and `other` share the exact same underlying `PaintGeometry` allocation.
    pub fn shares_geometry(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.geometry, &other.geometry)
    }

    /// Copies only tables into `dst` when `dst` already holds this geometry serial;
    /// otherwise refreshes all fields.
    pub fn sync_into_paint(&self, dst: &mut Paint) {
        dst.width = self.width;
        dst.height = self.height;
        dst.time = self.time;
        let same = self
            .tables
            .same_quads_as
            .is_some_and(|s| dst.serial == s || dst.same_quads_as == Some(s))
            && dst.quads.len() == self.geometry.quads.len();
        if !same {
            let g = &*self.geometry;
            dst.quads.clone_from(&g.quads);
            dst.gradients.clone_from(&g.gradients);
            dst.stops.clone_from(&g.stops);
            dst.filters.clone_from(&g.filters);
            dst.rounds.clone_from(&g.rounds);
            dst.groups.clone_from(&g.groups);
            dst.effects.clone_from(&g.effects);
            dst.points.clone_from(&g.points);
        }
        dst.transforms.clone_from(&self.tables.transforms);
        dst.alphas.clone_from(&self.tables.alphas);
        dst.generation = self.tables.generation;
        dst.serial = self.tables.serial;
        dst.same_quads_as = self.tables.same_quads_as;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bytemuck::Zeroable;

    #[test]
    fn retable_shares_arc_geometry_with_zero_quad_clones() {
        let geom = PaintGeometry {
            serial: 1,
            quads: vec![PaintQuad::zeroed(); 256],
            ..Default::default()
        };
        let base = SharedPaint {
            width: 1280.0,
            height: 720.0,
            time: 0.0,
            geometry: Arc::new(geom),
            tables: PaintTables {
                transforms: vec![IDENTITY, [2.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0]],
                alphas: vec![1.0, 0.5],
                generation: 1,
                serial: 1,
                same_quads_as: None,
            },
        };

        let next_tables = PaintTables {
            transforms: vec![IDENTITY, [1.5, 0.0, 0.0, 1.0, 10.0, 0.0, 0.0, 0.0]],
            alphas: vec![1.0, 0.75],
            generation: 2,
            serial: 2,
            same_quads_as: Some(1),
        };
        let retabled = base.retable(next_tables);

        assert!(base.shares_geometry(&retabled));
        assert_eq!(Arc::strong_count(&base.geometry), 2);
        assert_eq!(retabled.geometry.quads.len(), 256);
        assert_eq!(retabled.tables.same_quads_as, Some(1));
        assert_eq!(retabled.tables.alphas[1], 0.75);
    }

    #[test]
    fn sync_into_paint_skips_quad_copy_on_matching_serial() {
        let geom = PaintGeometry {
            serial: 4,
            quads: vec![PaintQuad::zeroed(); 64],
            ..Default::default()
        };
        let first = SharedPaint {
            width: 800.0,
            height: 600.0,
            time: 0.0,
            geometry: Arc::new(geom),
            tables: PaintTables {
                transforms: vec![IDENTITY],
                alphas: vec![1.0],
                generation: 1,
                serial: 4,
                same_quads_as: None,
            },
        };
        let mut flat = first.to_paint();
        let retabled = first.retable(PaintTables {
            transforms: vec![[0.5, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0]],
            alphas: vec![0.8],
            generation: 2,
            serial: 5,
            same_quads_as: Some(4),
        });
        let ptr_before = flat.quads.as_ptr();
        retabled.sync_into_paint(&mut flat);
        assert_eq!(flat.quads.as_ptr(), ptr_before);
        assert_eq!(flat.generation, 2);
        assert_eq!(flat.same_quads_as, Some(4));
        assert_eq!(flat.alphas, vec![0.8]);
    }
}
