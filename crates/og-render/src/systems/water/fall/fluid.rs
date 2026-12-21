//! A fall's water in the air as a fluid the renderer simulates
//! ([`crate::VisualFluid`], `visual_fluid.wgsl`): where the device runs
//! visual fluids, the water that leaves a lip is particles from there on,
//! and the curtain ([`super::curtain`]) is only the brink it draws down
//! over. The emitter ([`FluidLip`]) samples the measured discharge across
//! the lip, or the prescribed profile for an unresolved channel. Each strip
//! leaves at its own critical speed. The jet thins as it speeds up,
//! tears, strikes what stands in its way (the scene's colliders) and runs
//! off it, and what the air has broken of it is drawn white
//! (`fluid3d.wgsl`). The jet and receiving pool share one pressure grid.
//! Each first entry admits one particle to leave downstream. The pool
//! lies in the river's own channel ([`channel`]), a solid of the fluid's
//! like any collider of the scene.

use super::jet::Jet;
use crate::systems::water::body::{WaterBody, WaterForm};
use crate::visual_fluid::{FluidLip, Grid, LIP_THREADS, MAX_PARTICLES};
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
/// Flight headroom for slower threads and water running over obstacles.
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
        .filter_map(|fall| fluid(&Jet::new(fall), body, gravity, river.mist, &river.course))
        .collect()
}

/// Integrate the measured strip volumes over equal widths of the emitter.
/// A dry strip gives a flat CDF, so no interpolation can spawn water there.
fn threads(jet: &Jet, outflow: Option<(f32, &[f32])>) -> ([[f32; 2]; LIP_THREADS + 1], f32) {
    let mut table = [[0.0f32; 2]; LIP_THREADS + 1];
    let width = jet.fall.width / LIP_THREADS as f32;
    let volume = outflow.map_or(0.0, |(_, strips)| strips.iter().sum::<f32>());
    if outflow.is_some() && volume == 0.0 {
        return (table, 0.0);
    }
    let mut total = 0.0;
    for (k, entry) in table.iter_mut().take(LIP_THREADS).enumerate() {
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
            jet.q * width * jet.share((2.0 * k as f32 + 1.0) / LIP_THREADS as f32 - 1.0)
        };
        // Free overfall: depth scales with q^(2/3), velocity with q^(1/3).
        *entry = [total, (q / (width * jet.q)).cbrt().powi(2)];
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
    let (table, discharge) = threads(jet, outflow);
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
            rise,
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
        assert_eq!(lip.threads[0][0], 0.0);
        assert_eq!(lip.threads[LIP_THREADS][0], 1.0);
        let WaterForm::River(r) = &body.form else {
            unreachable!()
        };
        let jet = Jet::new(r.course.falls()[0]);
        let discharge = lip.threads[..LIP_THREADS]
            .iter()
            .map(|&[_, d]| d * d.sqrt())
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
        assert!(crate::visual_fluid::at_rest(shape).is_empty());
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    #[ignore = "requires GPU"]
    fn plunge_transfers_momentum_and_keeps_the_pool_after_shutoff() {
        use crate::visual_fluid::VisualFluids;
        use wgpu::BufferUsages as U;
        let renderer = crate::Renderer::new_blocking(&Default::default()).unwrap();
        let (device, queue) = (renderer.device(), renderer.queue());
        let mut solver = VisualFluids::new(device);
        let mut body = river();
        let WaterForm::River(r) = &mut body.form else {
            unreachable!()
        };
        let points = [Vec3::Y * 12.0, Vec3::Z * 0.2, Vec3::Z * 18.0];
        r.course = Arc::new(River::new(&points, 5.0, 2.0).unwrap());
        let f = fall_fluids(&body, -Vec3::Y * 9.81).remove(0);
        let mut slot = crate::fluid3d::VisualSlot {
            fluid: f.visual.unwrap(),
            first: 0,
            radius: f.radius,
            color: f.color,
            density: 1.0,
        };
        let n = slot.fluid.max_count;
        // The pool's lattice less what would stand in the channel's banks.
        let mut standing = 0;
        let bytes = u64::from(n + n.div_ceil(4)) * u64::from(crate::fluid3d::INSTANCE_VEC4S) * 16;
        let buffer = |size, usage| {
            crate::traffic::create_buffer(
                device,
                &wgpu::BufferDescriptor {
                    label: Some("plunge test"),
                    size,
                    usage,
                    mapped_at_creation: false,
                },
            )
        };
        let instances = buffer(bytes, U::STORAGE | U::COPY_SRC);
        let read = buffer(bytes, U::MAP_READ | U::COPY_DST);
        for tick in 0..=480 {
            if tick == 200 {
                Arc::make_mut(&mut slot.fluid).emit_rate = 0.0;
            }
            solver.prepare(
                device,
                queue,
                std::slice::from_ref(&slot),
                &[],
                &[],
                &Default::default(),
                tick,
                60.0,
                Vec3::ZERO,
                &instances,
            );
            let mut enc =
                crate::Encoder::new(device.create_command_encoder(&Default::default()), None);
            solver.encode(&mut enc);
            let sample = matches!(tick, 2 | 75 | 135 | 480);
            if sample {
                enc.copy_buffer_to_buffer(&instances, 0, &read, 0, bytes);
            }
            queue.submit([enc.finish()]);
            if !sample {
                continue;
            }
            let slice = read.slice(..);
            crate::traffic::map_async(&slice, wgpu::MapMode::Read, |result| result.unwrap());
            renderer.wait_idle().unwrap();
            {
                let view = slice.get_mapped_range().unwrap();
                let (parcels, spray) =
                    bytemuck::cast_slice::<_, [f32; 16]>(&view).split_at(n as usize);
                let live = parcels.iter().filter(|p| p[3] > 0.0).count();
                let underwater = parcels.iter().filter(|p| p[3] > 0.0 && p[1] < -0.1);
                let down = underwater.clone().filter(|p| p[13] < -1.0).count();
                let up = underwater.filter(|p| p[13] > 0.25).count();
                let bubbles = spray.iter().filter(|p| p[3] > 0.0 && p[1] < -0.05).count();
                eprintln!(
                    "tick {tick}: standing {standing}, live {live}, down {down}, up {up}, bubbles {bubbles}"
                );
                match tick {
                    2 => {
                        standing = parcels.iter().filter(|p| p[3] > 0.0 && p[1] < 6.0).count();
                        let lattice = slot.fluid.count as usize;
                        assert!(standing > lattice * 4 / 5 && standing < lattice);
                    }
                    75 => assert!(live > standing && down == 0 && bubbles == 0),
                    135 => {
                        assert!(down > 0 && up > 0 && bubbles > 0);
                        // A fresh sheet still has a liquid core. In flight,
                        // some parcels have pinched off before first contact.
                        let jet = parcels.iter().filter(|p| p[15] < 0.);
                        assert!(jet.clone().any(|p| p[1] > 11. && p[8] < 0.1));
                        assert!(jet.clone().any(|p| p[1] > 1. && p[1] < 6. && p[8] == 1.));
                        // Bulk water must not bounce back above two pool depths.
                        let rebound = parcels
                            .iter()
                            .filter(|p| p[3] > 0.0 && p[1] > 1.0 && p[13] > 0.0)
                            .count();
                        assert!(rebound < standing / 100, "{rebound} rising parcels");
                    }
                    _ => {
                        assert_eq!((live, bubbles), (standing, 0));
                        // The pool lies in the river's channel, 5 m wide
                        // and half a metre deep mid-stream: a quarter of a
                        // metre from a bank its bed is 0.33 m down, and no
                        // water stands under it or beyond the banks.
                        let astray = parcels
                            .iter()
                            .filter(|p| p[3] > 0.0)
                            .filter(|p| p[0].abs() > 2.6 || (p[0].abs() > 2.25 && p[1] < -0.4))
                            .count();
                        assert_eq!(astray, 0);
                        // Water finds its level: 4.7 s after the lip
                        // stops, the surface at the rock and at the outlet
                        // 8 m on are within a wave of each other. With the
                        // grid's sums cut towards zero the pool stood half
                        // a metre higher at the rock, like sand.
                        let surface = |from: f32, to: f32| {
                            parcels
                                .iter()
                                .filter(|p| {
                                    p[3] > 0.0 && p[0].abs() < 1.5 && p[2] > from && p[2] < to
                                })
                                .map(|p| p[1])
                                .fold(f32::MIN, f32::max)
                        };
                        let tilt = surface(0.0, 1.5) - surface(6.5, 8.0);
                        eprintln!("tilt {tilt}");
                        assert!(tilt.abs() < 0.35, "{tilt} m");
                    }
                }
            }
            read.unmap();
        }
    }

    #[test]
    fn dry_strips_do_not_emit_even_between_two_wet_streams() {
        let WaterForm::River(r) = river().form else {
            unreachable!()
        };
        let jet = Jet::new(r.course.falls()[0]);
        let (cdf, q) = threads(&jet, Some((4.0, &[0.1, 0.0, 0.3, 0.0])));
        assert!((q - 4.0).abs() < 1e-5);
        assert!(
            cdf[16..32]
                .iter()
                .all(|&[p, d]| (p - 0.25).abs() < 1e-6 && d == 0.0)
        );
        assert!(cdf[48..].iter().all(|&[p, d]| p == 1.0 && d == 0.0));
        assert_eq!(threads(&jet, Some((0.0, &[0.0; 3]))).1, 0.0);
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
        let (flux, _) = r.course.outflow(1).unwrap();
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
