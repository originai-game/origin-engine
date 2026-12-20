//! A fall's water in the air as a fluid the renderer simulates
//! ([`crate::VisualFluid`], `visual_fluid.wgsl`): where the device runs
//! visual fluids, the water that leaves a lip is particles from there on,
//! and the curtain ([`super::curtain`]) is only the brink it draws down
//! over. The lip is the emitter ([`FluidLip`]): the river's discharge over
//! its width in the threads its rock leaves ([`Jet::lip_depth`]), each from
//! its own rock's height at its own critical speed. From there the water
//! falls as water does: it thins as it speeds up, entrains air as the exposed sheet stretches,
//! tears, strikes what stands in its way (the scene's colliders) and runs
//! off it, and what the air has broken of it is drawn white
//! (`fluid3d.wgsl`). It has no walls:
//! what leaves the space about the fall, or goes under its pool's level,
//! goes back to the lip.
//!
//! The sink's top is the receiving surface. The solver records the actual
//! crossing there before the slot returns to the emitter.

use super::jet::Jet;
use crate::systems::water::body::{WaterBody, WaterForm};
use crate::visual_fluid::{FluidLip, Grid, LIP_THREADS, MAX_PARTICLES};
use crate::{Fluid3d, VisualFluid};
use glam::{Vec3, Vec3Swizzles};
use std::sync::Arc;

/// The cells a brink's water is deep: fewer and the sheet leaving the lip
/// is one particle thick, with no inside to hold it together.
const BRINK_CELLS: f32 = 2.5;
/// The cell's bounds (m): under the first the grid of a fall of any height
/// outgrows its budget and is coarsened anyway; over the second a thread is
/// a row of beads.
const CELL: [f32; 2] = [0.04, 0.12];
/// How long a particle's place is kept over its flight (the pool's slots
/// free as particles land; a fall never waits for one).
const RESIDENCE: f32 = 1.6;

/// The falls of `body` (a river's; none of another water's) as fluids to
/// draw with the scene's, under the world's `gravity`: one a fall, in the
/// body's frame as its course is.
pub fn fall_fluids(body: &WaterBody, gravity: Vec3) -> Vec<Fluid3d> {
    let WaterForm::River(river) = &body.form else {
        return Vec::new();
    };
    let g = gravity.length();
    if !(g.is_finite() && g > 1e-3) || gravity.y >= 0.0 {
        return Vec::new();
    }
    river
        .course
        .falls()
        .into_iter()
        .filter_map(|fall| {
            fluid(
                &Jet::new(fall),
                body,
                gravity,
                river.mist,
                river.course.outflow(fall.point),
            )
        })
        .collect()
}

/// Where each of [`LIP_THREADS`] equal shares of the lip's discharge ends
/// and the water's depth there, the mean of its discharge over the
/// mid-stream's and the deepest of its water over the mid-stream's.
fn threads(jet: &Jet) -> ([[f32; 2]; LIP_THREADS + 1], f32, f32) {
    const SAMPLES: usize = 1024;
    let at = |i: usize| 2.0 * i as f32 / SAMPLES as f32 - 1.0;
    let depths: Vec<f32> = (0..=SAMPLES).map(|i| jet.lip_depth(at(i))).collect();
    let shares: Vec<f32> = depths.iter().map(|d| d * d.sqrt()).collect();
    // The discharge from the left bank to each sample (trapezia).
    let mut sum = vec![0.0f32; SAMPLES + 1];
    for i in 1..=SAMPLES {
        sum[i] = sum[i - 1] + 0.5 * (shares[i - 1] + shares[i]);
    }
    let total = sum[SAMPLES].max(1e-9);
    let mut table = [[0.0f32; 2]; LIP_THREADS + 1];
    let mut i = 0;
    for (k, entry) in table.iter_mut().enumerate() {
        let want = total * k as f32 / LIP_THREADS as f32;
        while i + 1 < SAMPLES && sum[i + 1] < want {
            i += 1;
        }
        let f = ((want - sum[i]) / (sum[i + 1] - sum[i]).max(1e-9)).clamp(0.0, 1.0);
        *entry = [
            at(i) + (at(i + 1) - at(i)) * f,
            depths[i] + (depths[i + 1] - depths[i]) * f,
        ];
    }
    let deepest = depths.iter().copied().fold(0.0, f32::max);
    (table, total / SAMPLES as f32, deepest)
}

fn fluid(
    jet: &Jet,
    body: &WaterBody,
    gravity: Vec3,
    mist: f32,
    outflow: Option<f32>,
) -> Option<Fluid3d> {
    let fall = &jet.fall;
    let drop = jet.drop();
    if drop <= 0.0 || fall.width <= 0.0 {
        return None;
    }
    let heading = fall.heading.extend(0.0).xzy().normalize_or(Vec3::X);
    let across = heading.cross(Vec3::Y).normalize_or(Vec3::Z);
    let lip = jet.at(0.0).0;
    let (table, share, deepest) = threads(jet);
    let launch = jet.launch();
    let rise = jet.thread_rise(0.0);
    let time = (2.0 * (drop + rise) / gravity.length()).sqrt();
    let throw = launch * deepest.sqrt() * time;
    // The space about the fall: its width and what its water spreads, from
    // behind the lip to past where its fastest thread lands, from under its
    // pool's level to over its water.
    let side = 0.5 * fall.width + 1.0 + 0.1 * drop.min(20.0);
    let (mut lo, mut hi) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
    for x in [-side, side] {
        for z in [-0.5, throw + 1.5] {
            for y in [-(drop + 0.6), jet.depth + 0.5] {
                let p = lip + across * x + heading * z + Vec3::Y * y;
                lo = lo.min(p);
                hi = hi.max(p);
            }
        }
    }
    let (centre, size) = (0.5 * (lo + hi), hi - lo);
    let discharge = jet.q * fall.width * share;
    let mut shape = VisualFluid {
        key: jet.hash,
        count: 0,
        centre,
        // No block of its own; the grid reads its height for how fast its
        // water can fall.
        size,
        bounds: size,
        cell: (jet.brink / BRINK_CELLS).clamp(CELL[0], CELL[1]),
        max_count: 1,
        gravity,
        emit_rate: 1.0,
        emit_at: lip,
        emit_velocity: heading * launch,
        sink: Some((
            lo - Vec3::ONE,
            Vec3::new(hi.x + 1.0, fall.foot.y, hi.z + 1.0),
        )),
        lip: Some(FluidLip {
            mist,
            across,
            half_width: 0.5 * fall.width,
            brink: jet.brink,
            rise,
            threads: table,
        }),
        open: true,
        ..VisualFluid::default()
    };
    // The particles its discharge is at the grid's cell, coarser until its
    // water in the air fits the pool.
    let (rate, cell, volume) = loop {
        let grid = Grid::of(&shape, 1.0 / 60.0);
        let volume = grid.cell.powi(3) / grid.rest_density.max(0.5);
        let rate = discharge / volume;
        if rate * time * RESIDENCE <= MAX_PARTICLES as f32 || shape.cell > 4.0 {
            break (rate, grid.cell, volume);
        }
        shape.cell = grid.cell.max(shape.cell) * 1.1;
    };
    // Keep the allocation fixed as the flux changes, so a new rate never
    // destroys the particles already in flight.
    shape.emit_rate = outflow.map_or(rate, |q| q / volume);
    shape.max_count = ((rate * time * RESIDENCE).ceil() as u32).clamp(1, MAX_PARTICLES);
    // The river's own water: what a metre of it keeps of the light through
    // it.
    let extinction = body.optics.extinction().max(Vec3::splat(1e-4));
    let keeps = (-extinction).exp();
    let seen = body.optics.seen_extinction().max(1e-4);
    Some(Fluid3d {
        particles: Arc::from(Vec::new()),
        colors: None,
        color: keeps.clamp(Vec3::splat(0.02), Vec3::splat(0.98)),
        opacity: (1.0 - (-seen).exp()).clamp(0.0, 0.999),
        radius: 0.6 * cell,
        volume,
        reflectivity: 1.0,
        refraction: 1.0,
        smoothing: 1.0,
        visual: Some(Arc::new(shape)),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::systems::water::body::RiverForm;
    use og_env::river::River;

    fn river() -> WaterBody {
        let points = [
            Vec3::new(0.0, 12.0, -40.0),
            Vec3::new(0.0, 12.0, -30.0),
            Vec3::new(0.0, 0.0, -29.8),
            Vec3::new(0.0, 0.0, 20.0),
        ];
        WaterBody {
            form: WaterForm::River(RiverForm {
                course: Arc::new(River::new(&points, 5.0, 1.5).expect("a river")),
                mist: 1.0,
            }),
            ..WaterBody::default()
        }
    }

    /// A fall's fluid carries the water its lip does: its particles a second
    /// are the lip's discharge, told in shares that run from bank to bank.
    #[test]
    fn a_falls_fluid_carries_its_lips_discharge() {
        let body = river();
        let fluids = fall_fluids(&body, Vec3::new(0.0, -9.81, 0.0));
        assert_eq!(fluids.len(), 1);
        let shape = fluids[0].visual.as_ref().expect("simulated");
        let lip = shape.lip.as_ref().expect("a lip");
        assert!(lip.threads.windows(2).all(|w| w[0][0] <= w[1][0]));
        assert!(lip.threads[0][0] >= -1.0 && lip.threads[LIP_THREADS][0] <= 1.0);
        let WaterForm::River(r) = &body.form else {
            unreachable!()
        };
        let jet = Jet::new(r.course.falls()[0]);
        let (_, share, _) = threads(&jet);
        let discharge = jet.q * jet.fall.width * share;
        let carried = shape.emit_rate * fluids[0].volume;
        assert!((carried - discharge).abs() < 1e-3 * discharge);
        // It keeps every particle through its flight, and has no walls.
        assert!(shape.open && shape.max_count as f32 >= shape.emit_rate * jet.time);
    }

    #[test]
    fn measured_flux_controls_births_without_reallocating_the_pool() {
        let mut body = river();
        let g = -Vec3::Y * 9.81;
        let before = fall_fluids(&body, g);
        let WaterForm::River(r) = &mut body.form else {
            unreachable!()
        };
        Arc::make_mut(&mut r.course).advance(1. / 60.);
        let flux = r.course.outflow(1).unwrap();
        let after = fall_fluids(&body, g);
        let f = after[0].visual.as_ref().unwrap();
        assert!(flux > 0.0 && (f.emit_rate * after[0].volume - flux).abs() < 1e-5);
        assert_eq!(f.max_count, before[0].visual.as_ref().unwrap().max_count);
    }

    #[test]
    fn only_a_rivers_falls_are_fluids() {
        assert!(fall_fluids(&WaterBody::default(), Vec3::new(0.0, -9.81, 0.0)).is_empty());
        assert!(fall_fluids(&river(), Vec3::ZERO).is_empty());
    }
}
