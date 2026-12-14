//! Cooked branch/leaf attributes and the wind contract shared by tree passes.
//!
//! Anchor-coherent detail motion follows SeedThree (MIT, SkyeShark 2026;
//! third_party/vegetation/SeedThree.LICENSE). Conservative deformation bounds
//! follow threejs-nanites' per-type wind-margin approach (MIT, Victor Zakharov
//! 2026; third_party/vegetation/threejs-nanites.LICENSE), derived here for
//! rotations rather than its translations. GPU Gems 3 chapter 16 and Pivot
//! Painter are technique references only; no Epic/NVIDIA source is included.

use crate::{WIND_WAVELENGTH, Wind, wind::WindSample};
use glam::Vec3;
pub use og_render_data::foliage::*;

/// The binding-free foliage include every tier that draws a foliage mesh
/// shares (the meshlet path, the scattered copies and their cards): the
/// one wind response (foliage_sway.wgsl), the leaves' and the grass's
/// year (foliage_season.wgsl), and the crown's dome normal and
/// self-shadowing (foliage_canopy.wgsl). Prepend [`WIND_WGSL`] and
/// [`WIND_LEAN_WGSL`] once: the gust sampler is shared with grass.
pub const WGSL: &str = concat!(
    wgsl!("foliage_sway.wgsl"),
    wgsl!("foliage_season.wgsl"),
    wgsl!("foliage_canopy.wgsl")
);
pub const WIND_WGSL: &str = wgsl!("wind_common.wgsl");
/// The simulated wind field's lean the trunk bends by (after [`WIND_WGSL`]).
pub const WIND_LEAN_WGSL: &str = wgsl!("wind_lean.wgsl");

/// Immutable attachment phases, shared by both drawn states and every
/// instance. Same signed centimetre grid as foliage_sway.wgsl sway_seed.
pub(crate) fn attachment_seeds(v: &FoliageVertex) -> [f32; 2] {
    [v.branch, v.leaf].map(|[x, y, z, _]| {
        let [x, y, z] = [x, y, z].map(|v| (v * 100.0 + 0.5).floor() as i32 as u32);
        og_core::hash::unit24(og_core::hash::pcg(
            x.wrapping_mul(73_856_093)
                ^ y.wrapping_mul(19_349_663)
                ^ z.wrapping_mul(83_492_791)
                ^ 0x5a7f1e3,
        ))
    })
}

/// Both drawn states, shared by meshlets and conventional instancing.
pub(crate) fn foliage_winds(
    scene: &crate::RenderScene,
    previous: Option<WindSample>,
    grids: [crate::wind_field::WindGrid; 2],
) -> ([Wind; 2], [FoliageWind; 2]) {
    let current = WindSample::drawn(scene, previous);
    let old = previous.unwrap_or(current);
    let old_grid = if previous.is_some() {
        grids[1]
    } else {
        grids[0]
    };
    (
        [current.wind, old.wind],
        [
            FoliageWind::sample(current, 0.0, scene.frame.origin, grids[0]),
            FoliageWind::sample(old, 0.0, scene.frame.origin, old_grid),
        ],
    )
}

/// foliage_sway.wgsl's `FoliageWind`: its explicit input, no bindings in that include.
/// Build the previous value from the last *drawn* wind, tick and rate, with the
/// current render origin (previous transforms have already been rebased).
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub struct FoliageWind {
    pub dir_strength: [f32; 4],
    /// gust, model height, and the two reduced travelling-wave phases.
    pub gust_top: [f32; 4],
    /// xyz: render origin; w: travelling-wave wavenumber.
    pub origin: [f32; 4],
    /// Its own drawn state's gust scroll, not the current wind at an old tick.
    pub(crate) field: crate::wind::WindFieldGpu,
}

impl FoliageWind {
    /// og.Wind at continuous render time `time_s`, read with the simulated
    /// field of grid `grid` (`wind_field.rs`; [`crate::wind_field::NO_GRID`]:
    /// analytic alone).
    pub fn at_time(
        wind: Wind,
        time_s: f64,
        top: f32,
        origin: Vec3,
        grid: crate::wind_field::WindGrid,
    ) -> Self {
        Self::sample(WindSample::at(wind, time_s, None), top, origin, grid)
    }

    fn sample(
        sample: WindSample,
        top: f32,
        origin: Vec3,
        grid: crate::wind_field::WindGrid,
    ) -> Self {
        let wind = sample.wind;
        let field = crate::wind::field_gpu_at(sample, origin, grid);
        let direction = Vec3::new(wind.direction.x, 0.0, wind.direction.z).normalize_or(Vec3::X);
        Self {
            dir_strength: direction.extend(wind.strength.max(0.0)).to_array(),
            gust_top: [
                wind.gust.clamp(0.0, 1.0),
                top,
                field.travel[0],
                field.travel[1],
            ],
            origin: origin
                .extend(std::f32::consts::TAU / WIND_WAVELENGTH)
                .to_array(),
            field,
        }
    }

    /// og.Wind at `tick`, read with the simulated field of grid `grid`
    /// (`wind_field.rs`; [`crate::wind_field::NO_GRID`]: analytic alone).
    pub fn new(
        wind: Wind,
        tick: u64,
        tick_rate: f32,
        top: f32,
        origin: Vec3,
        grid: crate::wind_field::WindGrid,
    ) -> Self {
        Self::at_time(
            wind,
            tick as f64 / f64::from(tick_rate.max(1e-3)),
            top,
            origin,
            grid,
        )
    }
}
