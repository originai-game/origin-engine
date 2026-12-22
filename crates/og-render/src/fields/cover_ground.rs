//! A terrain as the placement kernel (og-cover) reads it: its
//! [`og_cover::rules::Ground`] and rasters, and `cover_ground.wgsl`, the
//! host that answers the kernel's `cover_texel` from the terrain's group.
//!
//! **The cover frame.** On a terrain, the kernel's positions are its own
//! space's x and z measured from the first sample of the world's grid
//! ([`crate::TerrainData::start`] samples before the terrain's -x, -z
//! corner), in whole [`og_cover::fixed::UNITS`] per metre ([`CoverFrame`]),
//! and its heights are the terrain space's y. Every reader of a terrain's
//! cover (the copies' placement, the blades, the cover field) uses this
//! frame, so each finds the same texels at the same point, and terrains
//! cut from one field grow what the whole would.
//!
//! **Rasters.** [`HEIGHT`] (the level-0 samples), [`HOLE`] (the cells,
//! with holes) and one [`control`] raster per layer (its channel of the
//! control map), each over the whole field and its halo (a control map
//! only where it holds the halo's texels): the tiles' borders and
//! residency stay in the host. A reader's own rasters (density maps)
//! follow the layers' (from `2 + layers`); the host hands those to the
//! reader's `cover_texel_extra(raster - 2 - layers, c, r)`.

use crate::ground::TerrainLayer;
use crate::terrain_tiles::TerrainLayout;
use glam::{DVec2, Vec2};
use og_cover::fixed::{NONE, UNITS};
use og_cover::grid::Area;
use og_cover::raster::{FORMAT_BYTE, FORMAT_HEIGHT, Raster, height_of, steepness_of_degrees};
use og_cover::rules::{Ground, Layer, MAX_LAYERS};

/// The level-0 heights.
pub(crate) const HEIGHT: u32 = 0;
/// The hole mask's cells (a byte: 255 cut).
pub(crate) const HOLE: u32 = 1;

/// Layer `i`'s control channel.
pub(crate) fn control(i: usize) -> u32 {
    2 + i as u32
}

/// Where a terrain lies in its cover frame: its -x, -z corner's units,
/// taken off as whole numbers before anything is a float, so that a place
/// is as fine far from the world's first sample as beside it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct CoverFrame {
    size: Vec2,
    /// The -x, -z corner and the +x, +z one.
    corner: [i32; 2],
    end: [i32; 2],
    /// The -x, -z corner in metres, and how far past its units it lies.
    metres: DVec2,
    past: Vec2,
}

/// The unit `metres` from the world's first sample lies in.
fn unit(metres: DVec2) -> [i32; 2] {
    let u = (metres * f64::from(UNITS)).floor();
    [u.x as i32, u.y as i32]
}

impl CoverFrame {
    pub(crate) fn of(layout: &TerrainLayout) -> CoverFrame {
        // Two terrains sharing an edge compute it alike: one spacing times
        // one sample's index.
        let quads = [layout.columns - 1, layout.rows - 1];
        let at = |sample: [i32; 2]| {
            layout.size.as_dvec2() * DVec2::from(sample.map(f64::from))
                / DVec2::from(quads.map(f64::from))
        };
        let metres = at(layout.start);
        let corner = unit(metres);
        CoverFrame {
            size: layout.size,
            corner,
            end: unit(at([0, 1].map(|k| layout.start[k] + quads[k] as i32))),
            metres,
            past: (metres - DVec2::from(corner.map(f64::from)) / f64::from(UNITS)).as_vec2(),
        }
    }

    /// The terrain's -x, -z corner (units).
    pub(crate) fn corner(&self) -> [i32; 2] {
        self.corner
    }

    /// A point of the terrain's space (x, z), in units.
    pub(crate) fn units(&self, local: Vec2) -> [i32; 2] {
        let p = (local + self.size * 0.5 + self.past) * UNITS as f32;
        [
            self.corner[0] + p.x.floor() as i32,
            self.corner[1] + p.y.floor() as i32,
        ]
    }

    /// Units back in the terrain's space, in metres.
    pub(crate) fn metres(&self, u: [i32; 2]) -> Vec2 {
        Vec2::new(
            (u[0] - self.corner[0]) as f32,
            (u[1] - self.corner[1]) as f32,
        ) / UNITS as f32
            - self.past
            - self.size * 0.5
    }

    /// What the terrain holds of square `at` of the world's grid of `step`
    /// metres (units): squares and terrains that share an edge share its
    /// unit, so every point is one's.
    pub(crate) fn square(&self, at: [i32; 2], step: f32) -> Area {
        let edge = |at: [i32; 2]| {
            let u = unit(DVec2::from(at.map(f64::from)) * f64::from(step));
            [0, 1].map(|k| u[k].clamp(self.corner[k], self.end[k]))
        };
        Area {
            lo: edge(at),
            hi: edge(at.map(|v| v + 1)),
        }
    }

    /// The corner in steps of `step` metres from the world's first sample.
    pub(crate) fn corner_in(&self, step: f32) -> DVec2 {
        self.metres / f64::from(step)
    }

    /// The world's grid of `step`-metre squares under the corner: the
    /// square it lies in, and how far into it (m).
    pub(crate) fn grid(&self, step: Vec2) -> ([i32; 2], Vec2) {
        let step = step.as_dvec2();
        let first = (self.metres / step).floor();
        (
            [first.x as i32, first.y as i32],
            (self.metres - first * step).as_vec2(),
        )
    }
}

/// A terrain's ground for the kernel and its rasters (indexed as the
/// constants above; a reader appends its own).
pub(crate) struct CoverGround {
    pub ground: Ground,
    pub rasters: Vec<Raster>,
}

/// The ground of a terrain laid out as `layout` with `layers`.
pub(crate) fn ground_of(
    layout: &TerrainLayout,
    layers: &[TerrainLayer],
    moisture: og_cover::rules::Moisture,
) -> CoverGround {
    let size = layout.size.as_dvec2();
    let quads = [f64::from(layout.columns - 1), f64::from(layout.rows - 1)];
    let cell = [size.x / quads[0], size.y / quads[1]];
    let halo = layout.halo;
    let first = layout.start.map(|s| s - halo as i32);
    let cells = [layout.columns - 1 + 2 * halo, layout.rows - 1 + 2 * halo];
    let mut rasters = vec![
        Raster::new(
            first,
            [layout.columns + 2 * halo, layout.rows + 2 * halo],
            cell,
            [0.0, 0.0],
            FORMAT_HEIGHT,
        ),
        Raster::new(first, cells, cell, [0.5, 0.5], FORMAT_BYTE),
    ];
    let layers = &layers[..layers.len().min(MAX_LAYERS)];
    let map = (layout.control > 0).then(|| {
        if layout.halo_control {
            return Raster::new(first, cells, cell, [0.5, 0.5], FORMAT_BYTE);
        }
        let (tx, tz) = layout.tiles(0);
        let per = f64::from(layout.control);
        let step = [0, 1].map(|k| f64::from(layout.tile) * cell[k] / per);
        // Its first texel on the world's grid of them, which the field's
        // first sample may lie a part of a texel into.
        let start = layout
            .start
            .map(|s| f64::from(s) * per / f64::from(layout.tile));
        Raster::new(
            start.map(|s| s.floor() as i32),
            [layout.control * tx, layout.control * tz],
            step,
            start.map(|s| 0.5 + s - s.floor()),
            FORMAT_BYTE,
        )
    });
    let band = |lo: f32, hi: f32, fade: f32, of: &dyn Fn(f32) -> i32| {
        let f = fade.max(0.0);
        [of(lo - f), of(lo), of(hi), of(hi + f)]
    };
    let slope = |d: f32| steepness_of_degrees(f64::from(d.clamp(0.0, 90.0)));
    let altitude = |m: f32| height_of(m);
    let mut ground = Ground {
        height: Some(HEIGHT),
        hole: layout.holes.then_some(HOLE),
        layers: Vec::with_capacity(layers.len()),
        clearings: Vec::new(),
        water: og_cover::rules::Water::default(),
        moisture,
    };
    for (i, l) in layers.iter().enumerate() {
        let id = match map {
            Some(r) => {
                rasters.push(r);
                control(i)
            }
            None => {
                // Keep the ids dense: a reader's rasters follow `extra`.
                rasters.push(Raster::default());
                NONE
            }
        };
        ground.layers.push(Layer {
            control: id,
            slope: band(l.slope[0], l.slope[1], l.slope_fade, &slope),
            altitude: band(l.altitude[0], l.altitude[1], l.altitude_fade, &altitude),
        });
    }
    CoverGround { ground, rasters }
}

/// The host's WGSL (`cover_texel` over terrain.wgsl's group, the pyramid
/// level read in `cover_lod`); after terrain.wgsl and before the kernel's
/// rules. The reader defines `cover_texel_extra`.
pub(crate) const WGSL: &str = wgsl!("cover_ground.wgsl");
