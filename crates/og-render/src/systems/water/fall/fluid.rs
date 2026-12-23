//! A fall's water in the air as a fluid the renderer simulates
//! ([`crate::VisualFluid`], `visual_fluid.wgsl`): where the device runs
//! visual fluids, the water that leaves a lip is particles from there on,
//! and the curtain ([`super::curtain`]) is only the brink it draws down
//! over. The emitter ([`FluidLip`]) samples the measured discharge and the
//! level across the lip, or the prescribed profile for an unresolved
//! channel. Each strip leaves at its own critical speed. The jet thins as it speeds up,
//! tears, strikes what stands in its way (the scene's colliders) and runs
//! off it, and what the air has broken of it is drawn white
//! (`fluid3d.wgsl`). The jet and receiving pool share one pressure grid.
//! Each first entry admits one particle to leave downstream. The pool
//! lies in the river's own channel ([`channel`]), a solid of the fluid's
//! like any collider of the scene.

use super::jet::Jet;
use crate::fluid::{FluidLip, Grid, LIP_THREADS, MAX_PARTICLES};
use crate::systems::water::body::{WaterBody, WaterForm};
use crate::{Fluid3d, SceneCollider, VisualFluid};
use glam::{Vec3, Vec3Swizzles};
use og_env::river::River;
use std::sync::Arc;

/// The cells a brink's water is deep: fewer and the sheet leaving the lip
/// is one particle thick, with no inside to hold it together.
const BRINK_CELLS: f32 = 2.5;
/// The cell's bounds (m): under the first the grid of a fall of any height
/// outgrows its budget and is coarsened anyway; over the second a thread is
/// a row of beads.
const CELL: [f32; 2] = [0.04, 0.12];
/// The share of the light water scatters that it sends back
/// (water_optics.wgsl `WATER_BACKSCATTER`).
const BACKSCATTER: f32 = 2.0 * (0.8 * 0.0229 + 0.2 * 0.5);
/// Flight headroom for slower threads and water running over obstacles.
const RESIDENCE: f32 = 1.6;

/// The most falls that are fluids at once. A stream down a mountain has
/// dozens, each up to [`MAX_PARTICLES`] on a grid of its own, and every one
/// of them costs what the nearest does.
const FALLS: usize = 4;
/// How much larger another fall has to look before it takes the place of
/// one that is a fluid: a fluid starts from an empty lip, so two alike must
/// not trade places as the eye moves.
const KEEP: f32 = 1.25;

/// Which of the scene's falls are fluids: the [`FALLS`] that look largest
/// from the eye, wherever it looks, so that turning round restarts none.
#[derive(Debug, Default)]
pub struct FallFluids {
    /// Their keys as last drawn.
    chosen: Vec<u64>,
}

impl FallFluids {
    /// The falls of `bodies` (their rivers') to draw as fluids with the
    /// scene's for an `eye` in the bodies' frame, under the world's
    /// `gravity`, each told to its river ([`super::super::body::RiverForm::fluids`]).
    pub fn draw(&mut self, bodies: &mut [WaterBody], gravity: Vec3, eye: Vec3) -> Vec<Fluid3d> {
        let g = gravity.length();
        let falling = g.is_finite() && g > 1e-3 && gravity.y < 0.0;
        let mut falls = Vec::new();
        for (i, body) in bodies.iter_mut().enumerate() {
            let WaterForm::River(river) = &mut body.form else {
                continue;
            };
            river.fluids.clear();
            if !falling {
                continue;
            }
            for fall in river.course.falls() {
                let jet = Jet::new(fall);
                let down = fall.foot - fall.lip;
                let near = (eye - fall.lip).dot(down) / down.length_squared().max(1e-6);
                let away = eye.distance(fall.lip + down * near.clamp(0.0, 1.0));
                let looks = jet.drop().max(fall.width) / away.max(1.0);
                let kept = self.chosen.contains(&jet.hash);
                falls.push((looks * if kept { KEEP } else { 1.0 }, i, jet));
            }
        }
        falls.sort_by(|a, b| b.0.total_cmp(&a.0));
        self.chosen.clear();
        let mut out = Vec::new();
        for (_, i, jet) in falls {
            if out.len() == FALLS {
                break;
            }
            let body = &bodies[i];
            let WaterForm::River(river) = &body.form else {
                continue;
            };
            let Some(drawn) = fluid(&jet, body, gravity, river.mist, &river.course) else {
                continue;
            };
            if let WaterForm::River(river) = &mut bodies[i].form {
                river.fluids.push((jet.fall.point, jet.hash));
            }
            self.chosen.push(jet.hash);
            out.push(drawn);
        }
        out
    }
}

/// Integrate the measured strip volumes over equal widths of the emitter.
/// A dry strip gives a flat CDF, so no interpolation can spawn water there.
/// Each leaves at the `level` the river has there (its place across the
/// lip, -1 to 1), where it is solved.
fn threads(
    jet: &Jet,
    outflow: Option<(f32, &[f32])>,
    level: impl Fn(f32) -> Option<f32>,
) -> ([[f32; 3]; LIP_THREADS + 1], f32) {
    let mut table = [[0.0f32; 3]; LIP_THREADS + 1];
    let middle = jet.at(0.0).0.y;
    let width = jet.fall.width / LIP_THREADS as f32;
    let volume = outflow.map_or(0.0, |(_, strips)| strips.iter().sum::<f32>());
    if outflow.is_some() && volume == 0.0 {
        return (table, 0.0);
    }
    let mut total = 0.0;
    for (k, entry) in table.iter_mut().take(LIP_THREADS).enumerate() {
        let across = (2.0 * k as f32 + 1.0) / LIP_THREADS as f32 - 1.0;
        let q = if let Some((flow, strips)) = outflow {
            let scale = strips.len() as f32 / LIP_THREADS as f32;
            let lo = k as f32 * scale;
            let hi = (k + 1) as f32 * scale;
            let mut part = 0.0;
            let first = lo.floor() as usize;
            for (offset, v) in strips[first..hi.ceil() as usize].iter().enumerate() {
                let i = (first + offset) as f32;
                part += v * (hi.min(i + 1.0) - lo.max(i));
            }
            flow * (part / volume)
        } else {
            jet.q * width * jet.share(across)
        };
        // Free overfall: depth scales with q^(2/3), velocity with q^(1/3).
        let depth = (q / (width * jet.q)).cbrt().powi(2);
        let rise = level(across).map_or_else(
            || jet.thread_rise(depth),
            |level| level - 0.5 * depth * jet.brink - middle,
        );
        *entry = [total, depth, rise];
        total += q;
    }
    table[LIP_THREADS][0] = total;
    if total > 0.0 {
        for entry in &mut table {
            entry[0] /= total;
        }
    }
    (table, total)
}

/// The most samples a side of the channel: what the packed colliders keep
/// of a height field (scene_colliders.rs `PATCH`).
const CHANNEL_SAMPLES: u32 = 64;

/// The channel under a fall, `across` its lip (`lip`, the frame the pool
/// is told in) from `-side` to `side` and from `back` behind it to `ahead`
/// of it along `heading`, sampled every
/// `step` or coarser: the river's bed where its lower reach runs
/// ([`River::bed`], shallowing to the banks), banks rising as steeply as
/// they are far outside it, and the rock the water falls from, standing a
/// sample behind the lip so the brink's water is born clear of it.
fn channel(
    course: &River,
    fall: &og_env::river::Fall,
    (lip, across, heading): (Vec3, Vec3, Vec3),
    (side, back, ahead): (f32, f32, f32),
    depth: f32,
    step: f32,
) -> SceneCollider {
    let samples = |length: f32| ((length / step).ceil() as u32 + 1).clamp(2, CHANNEL_SAMPLES);
    let (columns, rows) = (samples(2.0 * side), samples(back + ahead));
    let size = glam::Vec2::new(2.0 * side, back + ahead);
    let spacing = size / glam::Vec2::new((columns - 1) as f32, (rows - 1) as f32);
    let half = 0.5 * fall.width;
    let lower = fall.point + 1..course.points().len() - 1;
    let mut heights = Vec::with_capacity((columns * rows) as usize);
    // The field's z runs upstream: its x, the world's up and its z turn
    // as a right hand.
    for r in 0..rows {
        let along = ahead - r as f32 * spacing.y;
        for c in 0..columns {
            let x = c as f32 * spacing.x - side;
            let at = lip + across * x + heading * along;
            heights.push(if along < -spacing.y {
                fall.lip.y
            } else if let Some(bed) = course.bed(at.xz(), lower.clone()) {
                bed
            } else if x.abs() < half {
                fall.foot.y - depth * og_env::river::bank_profile(x / half)
            } else {
                fall.foot.y + x.abs() - half
            });
        }
    }
    let centre = lip + heading * (0.5 * (ahead - back));
    SceneCollider::HeightField {
        data: crate::TerrainData {
            size,
            columns,
            rows,
            heights: heights.into(),
            control: None,
            holes: None,
            halo: None,
            start: [0, 0],
        },
        transform: glam::Mat4::from_cols(
            across.extend(0.0),
            Vec3::Y.extend(0.0),
            (-heading).extend(0.0),
            Vec3::new(centre.x, 0.0, centre.z).extend(1.0),
        ),
    }
}

fn fluid(jet: &Jet, body: &WaterBody, gravity: Vec3, mist: f32, course: &River) -> Option<Fluid3d> {
    let fall = &jet.fall;
    let depth = course.depths()[fall.point + 1];
    let outflow = course.outflow(fall.point);
    let drop = jet.drop();
    if drop <= 0.0 || fall.width <= 0.0 {
        return None;
    }
    let heading = fall.heading.extend(0.0).xzy().normalize_or(Vec3::X);
    let across = heading.cross(Vec3::Y).normalize_or(Vec3::Z);
    let lip = jet.at(0.0).0;
    let level = |across: f32| {
        // A hair short of the lip, so the point is on the reach.
        let (a, b) = (course.points()[fall.point - 1].xz(), fall.lip.xz());
        let run = (b - a).normalize_or_zero();
        let p = b - 0.001 * run + run.perp() * (0.5 * across * fall.width);
        let water = course.on_reach(p, 0..fall.point)?;
        water.dry.is_none().then(|| super::brink_level(&water))
    };
    let (table, discharge) = threads(jet, outflow, |across| outflow.and_then(|_| level(across)));
    let launch = jet.launch();
    let rise = jet.thread_rise(0.0);
    let time = (2.0 * (drop + rise) / gravity.length()).sqrt();
    let throw = launch * time * RESIDENCE;
    let bed = fall.foot.y - depth;
    // The space about the fall: its width and what its water spreads, from
    // behind the lip to past where its fastest thread lands, from under its
    // pool's level to over its water.
    let side = 0.5 * fall.width + 1.0 + 0.1 * drop.min(20.0);
    let (mut lo, mut hi) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
    for x in [-side, side] {
        for z in [-0.5, throw + 1.5] {
            for y in [bed - lip.y - 0.5, jet.depth + 0.5] {
                let p = lip + across * x + heading * z + Vec3::Y * y;
                lo = lo.min(p);
                hi = hi.max(p);
            }
        }
    }
    let (centre, size) = (0.5 * (lo + hi), hi - lo);
    let capacity = jet.q * fall.width;
    let mut shape = VisualFluid {
        key: jet.hash,
        count: 0,
        centre,
        size,
        bounds: size,
        cell: (jet.brink / BRINK_CELLS).clamp(CELL[0], CELL[1]),
        max_count: 1,
        gravity,
        emit_rate: 1.0,
        emit_at: lip,
        emit_velocity: heading * launch,
        sink: Some((
            Vec3::new(lo.x - 1.0, bed, lo.z - 1.0),
            Vec3::new(hi.x + 1.0, fall.foot.y, hi.z + 1.0),
        )),
        lip: Some(FluidLip {
            pool: [0; 3],
            mist,
            across,
            half_width: 0.5 * fall.width,
            brink: jet.brink,
            flight: time,
            threads: table,
        }),
        open: true,
        ..VisualFluid::default()
    };
    let bed_under = |step: f32| {
        channel(
            course,
            fall,
            (lip, across, heading),
            (side, 0.5, throw + 1.5),
            depth,
            step,
        )
    };
    // Use the same parcel volume in the pool and jet. Coarsen both together
    // until the standing water and the full in-flight discharge fit.
    let (rate, cell, volume) = loop {
        let grid = Grid::of(&shape, 1.0 / 60.0);
        let volume = grid.cell.powi(3) / grid.rest_density.max(0.5);
        let rate = capacity / volume;
        let spacing = volume.cbrt();
        let pool = [fall.width, depth, throw + 1.0].map(|length| (length / spacing).floor() as u32);
        let count = pool.into_iter().fold(1u32, u32::saturating_mul);
        if count as f32 + rate * time * RESIDENCE <= MAX_PARTICLES as f32 {
            shape.lip.as_mut()?.pool = pool;
            shape.count = count;
            shape.solids = vec![bed_under(grid.cell)];
            break (rate, grid.cell, volume);
        }
        if !rate.is_finite() || !grid.cell.is_finite() {
            return None;
        }
        shape.cell = grid.cell.max(shape.cell) * 1.1;
    };
    // Keep the allocation fixed as the flux changes, so a new rate never
    // destroys the particles already in flight.
    shape.emit_rate = discharge / volume;
    shape.max_count =
        (shape.count + (rate * time * RESIDENCE).ceil() as u32).clamp(1, MAX_PARTICLES);
    // The river's own water: what a metre of it keeps of the light through
    // it.
    let extinction = body.optics.extinction().max(Vec3::splat(1e-4));
    let keeps = (-extinction).exp();
    let seen = body.optics.seen_extinction().max(1e-4);
    Some(Fluid3d {
        particles: Arc::from(Vec::new()),
        colors: None,
        color: keeps.clamp(Vec3::splat(0.02), Vec3::splat(0.98)),
        scattered: Some(BACKSCATTER * body.optics.scattering.max(Vec3::ZERO) / extinction),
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
                fluids: Vec::new(),
            }),
            ..WaterBody::default()
        }
    }

    fn fluids(body: &WaterBody, gravity: Vec3) -> Vec<Fluid3d> {
        FallFluids::default().draw(&mut [body.clone()], gravity, Vec3::ZERO)
    }

    /// A stream with more falls than may be fluids at once gives them to
    /// those by the eye, tells the river which, and does not trade two that
    /// look much alike.
    #[test]
    fn the_falls_that_look_largest_are_the_fluids() {
        // Twelve steps of 3 m, 40 m apart down -> z.
        let points: Vec<Vec3> = (0..12)
            .flat_map(|k| {
                let (y, z) = (-3.0 * k as f32, 40.0 * k as f32);
                [Vec3::new(0.0, y, z), Vec3::new(0.0, y, z + 39.8)]
            })
            .chain([Vec3::new(0.0, -36.0, 480.0), Vec3::new(0.0, -36.0, 500.0)])
            .collect();
        let mut bodies = [river()];
        let WaterForm::River(r) = &mut bodies[0].form else {
            unreachable!()
        };
        r.course = Arc::new(River::new(&points, 4.0, 1.5).expect("a river"));
        let falls = r.course.falls();
        assert_eq!(falls.len(), 12);
        let mut choice = FallFluids::default();
        let mut told = |z: f32| {
            let drawn = choice.draw(&mut bodies, -Vec3::Y * 9.81, Vec3::new(8.0, 0.0, z));
            let WaterForm::River(r) = &bodies[0].form else {
                unreachable!()
            };
            let mut keys: Vec<u64> = r.fluids.iter().map(|f| f.1).collect();
            let mut simulated: Vec<u64> = drawn
                .iter()
                .map(|f| f.visual.as_ref().unwrap().key)
                .collect();
            keys.sort_unstable();
            simulated.sort_unstable();
            assert_eq!(keys, simulated);
            let mut at: Vec<usize> = r
                .fluids
                .iter()
                .map(|f| falls.iter().position(|g| g.point == f.0).unwrap())
                .collect();
            at.sort_unstable();
            at
        };
        assert_eq!(told(30.0), [0, 1, 2, 3]);
        // Past half way between the first and the fifth, then well past it.
        assert_eq!(told(125.0), [0, 1, 2, 3]);
        assert_eq!(told(150.0), [1, 2, 3, 4]);
        assert_eq!(told(500.0), [8, 9, 10, 11]);
    }

    /// A fall's fluid carries the water its lip does: its particles a second
    /// are the lip's discharge, told in shares that run from bank to bank.
    #[test]
    fn a_falls_fluid_carries_its_lips_discharge() {
        let body = river();
        let fluids = fluids(&body, -Vec3::Y * 9.81);
        assert_eq!(fluids.len(), 1);
        let shape = fluids[0].visual.as_ref().expect("simulated");
        let lip = shape.lip.as_ref().expect("a lip");
        assert!(lip.threads.windows(2).all(|w| w[0][0] <= w[1][0]));
        assert_eq!(lip.threads[0][0], 0.0);
        assert_eq!(lip.threads[LIP_THREADS][0], 1.0);
        let WaterForm::River(r) = &body.form else {
            unreachable!()
        };
        let jet = Jet::new(r.course.falls()[0]);
        let discharge = lip.threads[..LIP_THREADS]
            .iter()
            .map(|&[_, d, _]| d * d.sqrt())
            .sum::<f32>()
            * jet.q
            * jet.fall.width
            / LIP_THREADS as f32;
        let carried = shape.emit_rate * fluids[0].volume;
        assert!((carried - discharge).abs() < 1e-3 * discharge);
        // The standing volume must not consume the flight budget.
        assert!(shape.count > 0 && shape.count == lip.pool.iter().product::<u32>());
        assert!(shape.open && (shape.max_count - shape.count) as f32 >= shape.emit_rate * jet.time);
        let grid = Grid::of(shape, 1.0 / 60.0);
        assert!((grid.spawn_step.element_product() - fluids[0].volume).abs() < 1e-7);
        assert!(crate::fluid::at_rest(shape).is_empty());
    }

    #[test]
    fn dry_strips_do_not_emit_even_between_two_wet_streams() {
        let WaterForm::River(r) = river().form else {
            unreachable!()
        };
        let jet = Jet::new(r.course.falls()[0]);
        let (cdf, q) = threads(&jet, Some((4.0, &[0.1, 0.0, 0.3, 0.0])), |_| None);
        assert!((q - 4.0).abs() < 1e-5);
        assert!(
            cdf[16..32]
                .iter()
                .all(|&[p, d, _]| (p - 0.25).abs() < 1e-6 && d == 0.0)
        );
        assert!(cdf[48..].iter().all(|&[p, d, _]| p == 1.0 && d == 0.0));
        assert_eq!(threads(&jet, Some((0.0, &[0.0; 3])), |_| None).1, 0.0);
    }

    #[test]
    fn measured_flux_controls_births_without_reallocating_the_pool() {
        let mut body = river();
        let g = -Vec3::Y * 9.81;
        let before = fluids(&body, g);
        let WaterForm::River(r) = &mut body.form else {
            unreachable!()
        };
        Arc::make_mut(&mut r.course).advance(1. / 60.);
        let (flux, _) = r.course.outflow(1).unwrap();
        let after = fluids(&body, g);
        let f = after[0].visual.as_ref().unwrap();
        assert!(flux > 0.0 && (f.emit_rate * after[0].volume - flux).abs() < 1e-5);
        assert_eq!(f.max_count, before[0].visual.as_ref().unwrap().max_count);
    }

    #[test]
    fn only_a_rivers_falls_are_fluids() {
        assert!(fluids(&WaterBody::default(), Vec3::new(0.0, -9.81, 0.0)).is_empty());
        assert!(fluids(&river(), Vec3::ZERO).is_empty());
    }
}
