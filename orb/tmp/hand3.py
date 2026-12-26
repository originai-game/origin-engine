R='/home/user/workspace/repo/crates/og-render/src/'
def ed(p,*subs):
    s=open(R+p).read()
    for a,b in subs:
        assert s.count(a)==1,(p,a[:90],s.count(a)); s=s.replace(a,b)
    open(R+p,'w').write(s)
ed('systems/water/fall/mod.rs',
('''            // ago it left the lip.
            let falls: Vec<(Jet, [f32; 2])>''','''            // ago it left the lip: none of a dry one's.
            let falls: Vec<(Jet, Option<[f32; 2]>)>'''),
('''                        _ if dry(&river.course, fall.point) => [f32::INFINITY; 2],
                        Some(fluid) => fluid.mesh,
                        None => [0.0, f32::INFINITY],
''','''                        _ if dry(&river.course, fall.point) => None,
                        Some(fluid) => Some(fluid.mesh),
                        None => Some([0.0, f32::INFINITY]),
'''),
('''            let points = |of: &dyn Fn(&Jet, [f32; 2]) -> bool| -> Vec<usize> {
                let falls = falls.iter().filter(|(jet, mesh)| of(jet, *mesh));
                falls.map(|(jet, _)| jet.fall.point).collect()
            };
            let left = points(&|jet, [from, to]| from > jet.time || to < jet.time);
            let bare = points(&|_, [from, _]| from > 0.0);
''','''            let without = |of: &dyn Fn(&Jet, [f32; 2]) -> bool| -> Vec<usize> {
                let falls = falls.iter().filter(|(j, m)| !m.is_some_and(|m| of(j, m)));
                falls.map(|(jet, _)| jet.fall.point).collect()
            };
            let left = without(&|jet, [from, to]| from <= jet.time && jet.time <= to);
            let bare = without(&|_, [from, _]| from <= 0.0);
'''),
('''                for (sheet, (_, mesh)) in sheets.iter().zip(&falls) {
                    // The river's own surface runs to a lip it is solved to.
                    let brink = mesh[0].is_finite() && !river.course.resolves(sheet.point);
''','''                for (sheet, (_, mesh)) in sheets.iter().zip(&falls) {
                    let Some(mesh) = mesh else { continue };
                    // The river's own surface runs to a lip it is solved to.
                    let brink = !river.course.resolves(sheet.point);
'''),
)
p='systems/water/prepare.rs'; s=open(R+p).read()
s=s.replace(".prepare(device, queue, &scene.world.water, &quality, view, fluids);",".prepare(device, queue, &scene.world.water, &quality, view, fluids);")
open(R+p,'w').write(s)
p='systems/water/fall/fluid.rs'; s=open(R+p).read()
i=s.index("/// The most falls that are fluids at once."); j=s.index("/// Integrate the measured strip volumes")
s=s[:i]+'''/// What the frame's falls may ask of the device together ([`Grid::work`]),
/// and one of them, whose cells grow until it fits: two torrents side by
/// side, each 2 m wide and 6 m high at the finest cells, some 2 ms of an RTX
/// 3090 apiece. A stream down a mountain has dozens of falls.
const WORK: f32 = 1.3e7;
const FALL_WORK: f32 = 0.5 * WORK;
/// How much larger another fall has to look before it takes the place of
/// one that is a fluid: a fluid starts from an empty lip, so two alike must
/// not trade places as the eye moves.
const KEEP: f32 = 1.25;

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
/// [`WORK`] has room for.
#[derive(Debug, Default)]
pub struct FallFluids {
    drawn: Vec<Drawn>,
    /// Every fall of the last frame, and its tick.
    known: Vec<u64>,
    tick: u64,
}

impl FallFluids {
    /// The falls of `bodies` (their rivers') to draw as fluids with the
    /// scene's for an `eye` in the bodies' frame, under the world's
    /// `gravity`, at a `tick` of so many a second, each told to its river
    /// ([`super::super::body::RiverForm::fluids`]).
    pub fn draw(
        &mut self,
        bodies: &mut [WaterBody],
        gravity: Vec3,
        eye: Vec3,
        (tick, rate): (u64, f32),
    ) -> Vec<Fluid3d> {
        if tick < self.tick {
            *self = FallFluids::default();
        }
        self.tick = tick;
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
                let drawn = |d: &Drawn| d.key == jet.hash && d.ended.is_none();
                let kept = self.drawn.iter().any(drawn);
                falls.push((looks * if kept { KEEP } else { 1.0 }, i, jet));
            }
        }
        falls.sort_by(|a, b| b.0.total_cmp(&a.0));
        let course = |i: usize| match &bodies[i].form {
            WaterForm::River(river) => &river.course,
            _ => unreachable!("only a river falls"),
        };
        let mut room = WORK;
        let mut wanted = Vec::new();
        for (_, i, jet) in &falls {
            if let Some(shape) = shape(jet, course(*i), gravity) {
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

'''+s[j:]
i=s.index("fn fluid(jet: &Jet, body: &WaterBody, gravity: Vec3, mist: f32, course: &River)"); j=s.index("#[cfg(test)]\nmod tests",i)
s=s[:i]+'''/// A fall's fluid but for the water in it: its space, its cells and the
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
    let heading = fall.heading.extend(0.0).xzy().normalize_or(Vec3::X);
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
            let work = Grid::of(&fluid, 1.0 / 60.0).work();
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
            scattered: Some(BACKSCATTER * body.optics.scattering.max(Vec3::ZERO) / extinction),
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

'''+s[j:]
s=s.replace("use crate::systems::water::body::{WaterBody, WaterForm};","use crate::systems::water::body::{FallFluid, WaterBody, WaterForm};")
s=s.replace("    let lower = fall.point + 1..course.points().len() - 1;\n",'''    // The segments its lower reach runs as far as the field does.
    let points = &course.points()[fall.point + 1..];
    let mut run = 0.0;
    let near = points.windows(2).take_while(|w| {
        let within = run <= ahead + side;
        run += w[0].xz().distance(w[1].xz());
        within
    });
    let lower = fall.point + 1..fall.point + 1 + near.count();
''')
open(R+p,'w').write(s)
p='/home/user/workspace/repo/crates/og-runtime/src/present/atmosphere/fluid.rs'; s=open(p).read()
a="    scene.world.fluids_3d = atmo.falls.draw(&mut scene.world.water, gravity, eye);\n"
assert a in s
s=s.replace(a,'''    let clock = (scene.frame.tick, scene.frame.tick_rate);
    scene.world.fluids_3d = (atmo.falls).draw(&mut scene.world.water, gravity, eye, clock);
''')
open(p,'w').write(s)
