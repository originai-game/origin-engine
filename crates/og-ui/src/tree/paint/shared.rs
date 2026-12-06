//! Copy-on-write paint geometry (`Arc<PaintGeometry>`) paired with lightweight
//! per-frame motion tables (`PaintTables`), enabling O(1) zero-quad-clone `retable()`.

use og_draw::paint::{
    ColorMatrix, IDENTITY, Paint, PaintEffect, PaintGradient, PaintGroup, PaintQuad, PaintRound,
    PaintStop,
};
use std::sync::Arc;

/// Immutable geometry tables written only during full `repaint()`, shared via `Arc`
/// between retained and drawn snapshots across `retable()` animation frames.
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
    /// Copies geometry tables from `paint` in place, retaining existing vector capacities.
    pub fn clone_from_paint(&mut self, paint: &Paint, serial: u64) {
        self.quads.clone_from(&paint.quads);
        self.groups.clone_from(&paint.groups);
        self.gradients.clone_from(&paint.gradients);
        self.stops.clone_from(&paint.stops);
        self.filters.clone_from(&paint.filters);
        self.rounds.clone_from(&paint.rounds);
        self.effects.clone_from(&paint.effects);
        self.points.clone_from(&paint.points);
        self.serial = serial;
    }
}

/// Lightweight mutable tables rewritten on animation frames (`transforms` + `alphas`).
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

/// Shared-geometry paint snapshot: `retable()` clones only `Arc<PaintGeometry>`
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
    /// Captures a full `repaint()` into `self`, reusing `Arc::make_mut` capacity when unshared.
    pub fn capture_full(&mut self, paint: &Paint, quads_serial: u64) {
        self.width = paint.width;
        self.height = paint.height;
        self.time = paint.time;
        Arc::make_mut(&mut self.geometry).clone_from_paint(paint, quads_serial);
        self.tables.transforms.clone_from(&paint.transforms);
        self.tables.alphas.clone_from(&paint.alphas);
        self.tables.generation = paint.generation;
        self.tables.serial = paint.serial;
        self.tables.same_quads_as = paint.same_quads_as;
    }

    /// Produces a retabled snapshot sharing the exact same `Arc<PaintGeometry>` allocation.
    pub fn retable_into(
        &self,
        dst: &mut Self,
        transforms: &[[f32; 8]],
        alphas: &[f32],
        generation: u64,
        serial: u64,
        quads_serial: u64,
    ) {
        dst.width = self.width;
        dst.height = self.height;
        dst.time = self.time;
        if !Arc::ptr_eq(&dst.geometry, &self.geometry) {
            dst.geometry = Arc::clone(&self.geometry);
        }
        dst.tables.transforms.clone_from_slice_or_vec(transforms);
        dst.tables.alphas.clone_from_slice_or_vec(alphas);
        dst.tables.generation = generation;
        dst.tables.serial = serial;
        dst.tables.same_quads_as = Some(quads_serial);
    }

    /// True if `self` and `other` point to the exact same `PaintGeometry` allocation.
    pub fn shares_geometry(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.geometry, &other.geometry)
    }
}

trait VecCopyExt<T: Copy> {
    fn clone_from_slice_or_vec(&mut self, src: &[T]);
}

impl<T: Copy> VecCopyExt<T> for Vec<T> {
    fn clone_from_slice_or_vec(&mut self, src: &[T]) {
        self.clear();
        self.extend_from_slice(src);
    }
}
