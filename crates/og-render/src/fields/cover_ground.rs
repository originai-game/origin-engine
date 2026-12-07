//! A terrain as the placement kernel (og-cover) reads it: its
//! [`og_cover::rules::Ground`] and rasters, and `cover_ground.wgsl`, the
//! host that answers the kernel's `cover_texel` from the terrain's group.
//!
//! **The cover frame.** On a terrain, the kernel's positions are its own
//! space's x and z measured from its -x, -z corner, in
//! [`og_cover::fixed::UNITS`] per metre ([`units`]), and its heights are
//! the terrain space's y. Every reader of a terrain's cover (the copies'
//! placement, the blades, the cover field) uses this frame, so each finds
//! the same texels at the same point.
//!
//! **Rasters.** [`HEIGHT`] (the level-0 samples), [`HOLE`] (the cells,
//! with holes) and one [`control`] raster per layer (its channel of the
//! control map), each over the whole field: the tiles' borders and
//! residency stay in the host. A reader's own rasters (density maps)
//! follow the layers' (from `2 + layers`); the host hands those to the
//! reader's `cover_texel_extra(raster - 2 - layers, c, r)`.

use crate::ground::TerrainLayer;
use crate::terrain_tiles::TerrainLayout;
use glam::Vec2;
use og_cover::fixed::{NONE, UNITS};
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

/// A point of the terrain's space (x, z) in the cover frame (units).
pub(crate) fn units(local: Vec2, size: Vec2) -> [i32; 2] {
    let p = (local + size * 0.5) * UNITS as f32;
    [p.x.floor() as i32, p.y.floor() as i32]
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
    let mut rasters = vec![
        Raster::new(
            [0, 0],
            [layout.columns, layout.rows],
            cell,
            [0.0, 0.0],
            FORMAT_HEIGHT,
        ),
        Raster::new(
            [0, 0],
            [layout.columns - 1, layout.rows - 1],
            cell,
            [0.5, 0.5],
            FORMAT_BYTE,
        ),
    ];
    let layers = &layers[..layers.len().min(MAX_LAYERS)];
    let map = (layout.control > 0).then(|| {
        let (tx, tz) = layout.tiles(0);
        let per = f64::from(layout.control);
        let step = [0, 1].map(|k| f64::from(layout.tile) * cell[k] / per);
        Raster::new(
            [0, 0],
            [layout.control * tx, layout.control * tz],
            step,
            [0.5, 0.5],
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
