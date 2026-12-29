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
use crate::systems::water::body::{FallAir, FallFluid, WaterBody, WaterForm};
use crate::{Camera, Fluid3d, SceneCollider, VisualFluid};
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

/// What a tick of a fall's `fluid` asks of the device, in passes over a cell.
/// A particle costs [`PARCEL`] of them, its 27 cells written twice and read
/// twice; one that waits for its turn next to nothing. The pool counts as
/// full to its box's corners: rock standing in it leaves less to do.
fn work(fluid: &VisualFluid) -> f32 {
    let grid = Grid::of(fluid, 1.0 / 60.0);
    let cells = grid.dims.map(|d| d as f32).iter().product::<f32>();
    let waiting = fluid.max_count.saturating_sub(fluid.count) as f32;
    let parcels = fluid.count as f32 + waiting / RESIDENCE;
    grid.substeps as f32 * (PARCEL * parcels + cells)
}
/// Measured pass by pass on an RTX 3090, over falls 2 m and 12 m wide.
const PARCEL: f32 = 52.0;

/// What the frame's falls may ask of the device together ([`work`]), and one
/// of them, whose cells grow until it fits: a torrent 2 m wide and 6 m high
/// at the finest cells, some 2 ms of an RTX 3090, and as much again. A
/// stream down a mountain has dozens of falls.
const WORK: f32 = 3.8e7;
const FALL_WORK: f32 = 0.5 * WORK;
/// How much larger another fall has to look before it takes the place of
/// one that is a fluid: a fluid starts from an empty lip, so two alike must
/// not trade places as the eye moves.
const KEEP: f32 = 1.25;

/// The least a fall drops to be a fluid (m). Its water takes air and tears
/// from 4.2 m/s on ([`super::jet`]), which it has after 0.9 m: a lower fall
/// lands as the clear sheet its curtain draws, and as particles only heaps
/// froth over a step a few cells high, in the room of a fall that breaks. A
/// fall's drop is its course's, so none crosses this as its water or the eye
/// moves.
const LEAST_DROP: f32 = 1.0;

/// The pixels a cell of a fall's water covers before it is a fluid: under
/// half of one its particles draw nothing the curtain does not.
const CELL_PIXELS: f32 = 0.5;

/// A fall that is a fluid.
#[derive(Debug)]
struct Drawn {
    key: u64,
    /// What it asks of the device.
    work: f32,
    /// The tick its lip became the fluid's, None where it was from the first,
    /// and the tick it became the curtain's again.
    began: Option<u64>,
    ended: Option<u64>,
    /// The channel under it, which stands as long as its course does.
    course: Arc<River>,
    channel: SceneCollider,
}

/// Which of the scene's falls are fluids: those that look largest from the
/// eye, wherever it looks, so that turning round restarts none, as many as
/// [`WORK`] has room for, of those high enough to break ([`LEAST_DROP`]) and
/// near enough to show a cell of their water ([`CELL_PIXELS`]).
#[derive(Debug, Default)]
pub struct FallFluids {
    drawn: Vec<Drawn>,
    /// Every fall of the last frame, and its tick.
    known: Vec<u64>,
    tick: u64,
}

impl FallFluids {
    /// The falls of `bodies` (their rivers') to draw as fluids with the
    /// scene's for a `camera` in the bodies' frame drawn so many pixels
    /// tall, under the world's `gravity` and in its `air`, at a `tick` of so
    /// many a second, each told
    /// to its river ([`super::super::body::RiverForm::fluids`]) with how the
    /// air blows over every fall. Under a `toon` style none is one: its
    /// curtain is the drawn sheet (`water_curtain.wgsl`), and the device is
    /// spared the simulation.
    pub fn draw(
        &mut self,
        bodies: &mut [WaterBody],
        toon: bool,
        (gravity, air): (Vec3, &og_env::air::Air),
        (camera, height): (&Camera, u32),
        (tick, rate): (u64, f32),
    ) -> Vec<Fluid3d> {
        if tick < self.tick {
            *self = FallFluids::default();
        }
        self.tick = tick;
        let g = gravity.length();
        let falling = !toon && g.is_finite() && g > 1e-3 && gravity.y < 0.0;
        let eye = camera.position;
        let view = (camera.projection).matrix(1.0, camera.near, camera.far);
        // How far off a metre covers one pixel.
        let pixel = crate::lod::pixel_distance(view, height);
        let mut falls = Vec::new();
        for (i, body) in bodies.iter_mut().enumerate() {
            let WaterForm::River(river) = &mut body.form else {
                continue;
            };
            river.fluids.clear();
            river.air.clear();
            for fall in river.course.falls() {
                let jet = Jet::new(fall);
                river.air.push(FallAir {
                    point: fall.point,
                    key: jet.hash,
                    wind: air.at(fall.foot),
                });
                if !falling || jet.drop() < LEAST_DROP {
                    continue;
                }
                let down = fall.foot - fall.lip;
                let near = (eye - fall.lip).dot(down) / down.length_squared().max(1e-6);
                let away = eye.distance(fall.lip + down * near.clamp(0.0, 1.0));
                let drawn = |d: &Drawn| d.key == jet.hash && d.ended.is_none();
                let kept = self.drawn.iter().any(drawn);
                // How large a metre of it looks.
                let looks = if kept { KEEP } else { 1.0 } / away.max(1.0);
                falls.push((looks, i, jet));
            }
        }
        let size = |(looks, _, jet): &(f32, usize, Jet)| looks * jet.drop().max(jet.fall.width);
        falls.sort_by(|a, b| size(b).total_cmp(&size(a)));
        let course = |i: usize| match &bodies[i].form {
            WaterForm::River(river) => &river.course,
            _ => unreachable!("only a river falls"),
        };
        let mut room = WORK;
        let mut wanted = Vec::new();
        for (looks, i, jet) in &falls {
            if let Some(shape) = shape(jet, course(*i), gravity) {
                if shape.cell * looks * pixel < CELL_PIXELS {
                    continue;
                }
                room -= shape.work;
                if room < 0.0 {
                    break;
                }
                wanted.push((*i, jet, shape));
            }
        }
        // One whose place is taken lets its last water fall before it goes,
        // and the next starts once there is room.
        let seconds = |since: u64| (tick - since) as f32 / rate.max(1.0);
        self.drawn.retain_mut(|d| {
            let Some((_, i, jet)) = falls.iter().find(|(_, _, jet)| jet.hash == d.key) else {
                return false;
            };
            if d.ended.is_none() && !wanted.iter().any(|(_, w, _)| w.hash == d.key) {
                d.ended = Some(tick);
            }
            d.course.same_course(course(*i))
                && d.ended.is_none_or(|at| seconds(at) < RESIDENCE * jet.time)
        });
        let mut used: f32 = self.drawn.iter().map(|d| d.work).sum();
        for (i, jet, shape) in &wanted {
            if self.drawn.iter().any(|d| d.key == jet.hash) {
                continue;
            }
            used += shape.work;
            if used > WORK {
                break;
            }
            self.drawn.push(Drawn {
                key: jet.hash,
                work: shape.work,
                began: self.known.contains(&jet.hash).then_some(tick),
                ended: None,
                course: course(*i).clone(),
                channel: shape.channel(jet, course(*i)),
            });
        }
        self.known.clear();
        self.known.extend(falls.iter().map(|(_, _, jet)| jet.hash));
        let mut out = Vec::new();
        for d in &self.drawn {
            let found = falls.iter().find(|(_, _, jet)| jet.hash == d.key);
            let Some((_, i, jet)) = found else { continue };
            let body = &bodies[*i];
            let WaterForm::River(river) = &body.form else {
                continue;
            };
            let Some(shape) = shape(jet, &river.course, gravity) else {
                continue;
            };
            let running = d.ended.is_none();
            out.push(shape.fluid(jet, body, river.mist, d.channel.clone(), running));
            if let WaterForm::River(river) = &mut bodies[*i].form {
                river.fluids.push(FallFluid {
                    point: jet.fall.point,
                    key: jet.hash,
                    mesh: match (d.began, d.ended) {
                        (_, Some(at)) => [0.0, seconds(at)],
                        (Some(at), _) => [seconds(at).max(f32::MIN_POSITIVE), f32::INFINITY],
                        (None, None) => [f32::INFINITY; 2],
                    },
                });
            }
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
    // The segments its lower reach runs as far as the field does.
    let points = &course.points()[fall.point + 1..];
    let mut run = 0.0;
    let near = points.windows(2).take_while(|w| {
        let within = run <= ahead + side;
        run += w[0].xz().distance(w[1].xz());
        within
    });
    let lower = fall.point + 1..fall.point + 1 + near.count();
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

/// A fall's fluid but for the water in it: its space, its cells and the
/// particles it needs, all the course's and the world's gravity's.
struct Shape {
    fluid: VisualFluid,
    /// What it asks of the device.
    work: f32,
    /// Metres a cell, and the water a particle stands for (m³).
    cell: f32,
    volume: f32,
    /// The lip's middle, along it and which way it falls.
    lip: Vec3,
    across: Vec3,
    heading: Vec3,
    /// Its half width, how far ahead of the lip it reaches, and the pool's
    /// depth (m).
    side: f32,
    ahead: f32,
    depth: f32,
}

fn shape(jet: &Jet, course: &River, gravity: Vec3) -> Option<Shape> {
    let fall = &jet.fall;
    let depth = course.depths()[fall.point + 1];
    let drop = jet.drop();
    if drop <= 0.0 || fall.width <= 0.0 {
        return None;
    }
    let heading = jet.toward();
    let across = heading.cross(Vec3::Y).normalize_or(Vec3::Z);
    let lip = jet.at(0.0).0;
    let launch = jet.launch();
    let rise = jet.thread_rise(0.0);
    let time = (2.0 * (drop + rise) / gravity.length()).sqrt();
    let throw = launch * time * RESIDENCE;
    let bed = fall.foot.y - depth;
    // The space about the fall: its width and what its water spreads, from
    // behind the lip to past where its fastest thread lands, from under its
    // pool's level to over its water.
    let side = 0.5 * fall.width + 1.0 + 0.1 * drop.min(20.0);
    let ahead = throw + 1.5;
    let (mut lo, mut hi) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
    for x in [-side, side] {
        for z in [-0.5, ahead] {
            for y in [bed - lip.y - 0.5, jet.depth + 0.5] {
                let p = lip + across * x + heading * z + Vec3::Y * y;
                lo = lo.min(p);
                hi = hi.max(p);
            }
        }
    }
    let (centre, size) = (0.5 * (lo + hi), hi - lo);
    let capacity = jet.q * fall.width;
    let mut fluid = VisualFluid {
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
            mist: 0.0,
            across,
            half_width: 0.5 * fall.width,
            brink: jet.brink,
            threads: [[0.0; 3]; LIP_THREADS + 1],
        }),
        open: true,
        ..VisualFluid::default()
    };
    // Use the same parcel volume in the pool and jet. Coarsen both together
    // until the standing water and the full in-flight discharge fit, and
    // the device keeps up.
    loop {
        let grid = Grid::of(&fluid, 1.0 / 60.0);
        let volume = grid.cell.powi(3) / grid.rest_density.max(0.5);
        let spacing = volume.cbrt();
        let pool = [fall.width, depth, throw + 1.0].map(|length| (length / spacing).floor() as u32);
        let count = pool.into_iter().fold(1u32, u32::saturating_mul);
        let most = count as f32 + capacity / volume * time * RESIDENCE;
        if !most.is_finite() || !grid.cell.is_finite() {
            return None;
        }
        if most <= MAX_PARTICLES as f32 {
            fluid.lip.as_mut()?.pool = pool;
            fluid.count = count;
            // Keep the allocation fixed as the flux changes, so a new rate
            // never destroys the particles already in flight.
            fluid.max_count = (most.ceil() as u32).clamp(1, MAX_PARTICLES);
            let work = work(&fluid);
            if work <= FALL_WORK {
                return Some(Shape {
                    fluid,
                    work,
                    cell: grid.cell,
                    volume,
                    lip,
                    across,
                    heading,
                    side,
                    ahead,
                    depth,
                });
            }
        }
        fluid.cell = grid.cell.max(fluid.cell) * 1.1;
    }
}

impl Shape {
    fn channel(&self, jet: &Jet, course: &River) -> SceneCollider {
        channel(
            course,
            &jet.fall,
            (self.lip, self.across, self.heading),
            (self.side, 0.5, self.ahead),
            self.depth,
            self.cell,
        )
    }

    /// The fluid as the river `body` runs over its lip now, or with the lip
    /// shut unless it is `running`.
    fn fluid(
        self,
        jet: &Jet,
        body: &WaterBody,
        mist: f32,
        channel: SceneCollider,
        running: bool,
    ) -> Fluid3d {
        let WaterForm::River(river) = &body.form else {
            unreachable!("only a river falls")
        };
        let (fall, course) = (&jet.fall, &river.course);
        let outflow = course.outflow(fall.point);
        let level = |across: f32| {
            // A hair short of the lip, so the point is on the reach.
            let (a, b) = (course.points()[fall.point - 1].xz(), fall.lip.xz());
            let run = (b - a).normalize_or_zero();
            let p = b - 0.001 * run + run.perp() * (0.5 * across * fall.width);
            let water = course.on_reach(p, 0..fall.point)?;
            water.dry.is_none().then(|| super::brink_level(&water))
        };
        let (table, discharge) =
            threads(jet, outflow, |across| outflow.and_then(|_| level(across)));
        let mut shape = self.fluid;
        shape.solids = vec![channel];
        let air = river.air.iter().find(|a| a.key == jet.hash);
        shape.wind = air.map_or(Vec3::ZERO, |a| a.wind);
        shape.emit_rate = if running {
            discharge / self.volume
        } else {
            0.0
        };
        if let Some(lip) = &mut shape.lip {
            lip.mist = mist;
            lip.threads = table;
        }
        // The river's own water: what a metre of it keeps of the light
        // through it.
        let extinction = body.optics.extinction().max(Vec3::splat(1e-4));
        let keeps = (-extinction).exp();
        let seen = body.optics.seen_extinction().max(1e-4);
        Fluid3d {
            particles: Arc::from(Vec::new()),
            colors: None,
            color: keeps.clamp(Vec3::splat(0.02), Vec3::splat(0.98)),
            scattered: Some(body.optics.scattering.max(Vec3::ZERO) / extinction),
            opacity: (1.0 - (-seen).exp()).clamp(0.0, 0.999),
            radius: 0.6 * self.cell,
            volume: self.volume,
            reflectivity: 1.0,
            refraction: 1.0,
            smoothing: 1.0,
            visual: Some(Arc::new(shape)),
        }
    }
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
                air: Vec::new(),
            }),
            ..WaterBody::default()
        }
    }

    fn fluids(body: &WaterBody, gravity: Vec3) -> Vec<Fluid3d> {
        let air = Default::default();
        let view = (&Camera::default(), 1080);
        FallFluids::default().draw(&mut [body.clone()], false, (gravity, &air), view, (0, 60.0))
    }

    /// A stream with more falls than the device keeps up with gives the room
    /// to those by the eye, and does not trade two that look much alike.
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
        // The fall of each fluid drawn at tick `t` by an eye at `z`, and the
        // seconds since its curtain's part of it left the lip.
        let mut at = |t: u64, z: f32| -> Vec<(usize, [f32; 2])> {
            let camera = Camera {
                position: Vec3::new(8.0, 0.0, z),
                ..Camera::default()
            };
            let world = (-Vec3::Y * 9.81, &Default::default());
            let drawn = choice.draw(&mut bodies, false, world, (&camera, 1080), (t, 60.0));
            let shapes = drawn.iter().map(|f| f.visual.as_ref().unwrap());
            let work: f32 = shapes.clone().map(|v| work(v)).sum();
            assert!(work <= WORK);
            let WaterForm::River(r) = &bodies[0].form else {
                unreachable!()
            };
            assert!(shapes.map(|v| v.key).eq(r.fluids.iter().map(|f| f.key)));
            let place = |f: &FallFluid| falls.iter().position(|g| g.point == f.point).unwrap();
            let mut out: Vec<_> = r.fluids.iter().map(|f| (place(f), f.mesh)).collect();
            out.sort_by_key(|f| f.0);
            out
        };
        let whole = [f32::INFINITY; 2];
        let first = at(0, 30.0);
        let many = first.len();
        assert!((2..12).contains(&many));
        assert!(first.iter().map(|f| f.0).eq(0..many));
        assert!(first.iter().all(|f| f.1 == whole));
        // Past half way between the first and the next in line, then well
        // past it.
        let half = 20.0 * many as f32 + 40.0;
        assert_eq!(at(60, half + 2.0), first);
        // The first's last water falls behind its curtain, and only then is
        // there room for the next, whose curtain falls ahead of it.
        let leaving = at(120, half + 30.0);
        assert_eq!(leaving[0], (0, [0.0, 0.0]));
        assert_eq!(leaving[1..], first[1..]);
        assert_eq!(at(150, half + 30.0)[0], (0, [0.0, 0.5]));
        let mut t = 151;
        while at(t, half + 30.0)[0].0 == 0 {
            t += 1;
            assert!(t < 300);
        }
        let next = at(t + 30, half + 30.0);
        assert!(next.iter().map(|f| f.0).eq(1..many + 1));
        assert!(next[many - 1].1[0] > 0.4 && next[many - 1].1[1] == f32::INFINITY);
        assert_eq!(next[..many - 1], first[1..]);
    }

    /// A fall too far to show its water's cells is its curtain alone, until
    /// a longer lens or a nearer eye shows them; then its curtain falls away
    /// ahead of the fluid, and the fluid behind the curtain on the way back.
    #[test]
    fn a_fall_too_small_to_see_is_no_fluid() {
        let mut bodies = [river()];
        let mut choice = FallFluids::default();
        let mut at = |t: u64, z: f32, fov_y_degrees: f32| {
            let camera = Camera {
                position: Vec3::new(0.0, 6.0, z),
                projection: crate::Projection::Perspective { fov_y_degrees },
                ..Camera::default()
            };
            let world = (-Vec3::Y * 9.81, &Default::default());
            let drawn = choice.draw(&mut bodies, false, world, (&camera, 1080), (t, 60.0));
            let WaterForm::River(r) = &bodies[0].form else {
                unreachable!()
            };
            assert_eq!(drawn.len(), r.fluids.len());
            r.fluids.first().map(|f| f.mesh)
        };
        assert_eq!(at(0, 700.0, 60.0), None);
        let zoomed = at(1, 700.0, 5.0).expect("a fluid through a long lens");
        assert!(zoomed[0] < 0.1 && zoomed[1] == f32::INFINITY);
        assert_eq!(at(60, 700.0, 60.0), Some([0.0, 0.0]));
        assert_eq!(at(400, 700.0, 60.0), None);
        assert!(at(401, 20.0, 60.0).is_some());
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

    /// A step of a stream is its curtain however near the eye, and leaves the
    /// room to a fall further down that breaks.
    #[test]
    fn a_low_fall_is_no_fluid() {
        let points = [
            Vec3::new(0.0, 5.0, -40.0),
            Vec3::new(0.0, 5.0, -10.0),
            Vec3::new(0.0, 4.1, -9.8),
            Vec3::new(0.0, 4.1, 20.0),
            Vec3::new(0.0, 2.9, 20.2),
            Vec3::new(0.0, 2.9, 60.0),
        ];
        let mut body = river();
        let WaterForm::River(r) = &mut body.form else {
            unreachable!()
        };
        r.course = Arc::new(River::new(&points, 5.0, 0.6).expect("a river"));
        let falls = r.course.falls();
        assert_eq!(falls.len(), 2);
        let camera = Camera {
            position: Vec3::new(0.0, 6.0, -8.0),
            ..Camera::default()
        };
        let world = (-Vec3::Y * 9.81, &Default::default());
        let mut bodies = [body];
        FallFluids::default().draw(&mut bodies, false, world, (&camera, 1080), (0, 60.0));
        let WaterForm::River(r) = &bodies[0].form else {
            unreachable!()
        };
        let drawn = r.fluids.iter().map(|f| f.point);
        assert!(drawn.eq([falls[1].point]));
    }

    #[test]
    fn only_a_rivers_falls_are_fluids() {
        assert!(fluids(&WaterBody::default(), Vec3::new(0.0, -9.81, 0.0)).is_empty());
        assert!(fluids(&river(), Vec3::ZERO).is_empty());
    }
}
