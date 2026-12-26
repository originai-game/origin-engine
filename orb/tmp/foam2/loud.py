def ed(f,rs):
    f='/tmp/wl/'+f; s=open(f).read()
    for a,b in rs:
        assert s.count(a)==1,(f,s.count(a),a[:80]); s=s.replace(a,b)
    open(f,'w').write(s)
ed('crates/og-env/src/water.rs',[
("""impl WaterShape {
    /// Whether `world""","""/// The power water loses near a point as it breaks ([`WaterShape::breaking`]):
/// what a fall, a rapid and the surf are heard by.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Breaking {
    /// Watts, what is lost farther off counted less.
    pub power: f32,
    /// The places it is lost at, from the point asked for, each times its power
    /// (W m): over `power`, the middle of them.
    pub moment: Vec3,
}

impl Breaking {
    /// Fresh water's density (kg/m³).
    pub(crate) const DENSITY: f32 = 1000.0;

    /// Adds `power` lost `off` from the point. It counts in full there and
    /// fades to none at `radius`, so nothing starts or stops at once as the
    /// point moves.
    pub(crate) fn add(&mut self, power: f32, off: Vec3, radius: f32) {
        let share = (1.0 - off.length_squared() / (radius * radius)).max(0.0);
        let power = power * share * share;
        self.power += power;
        self.moment += off * power;
    }
}

impl WaterShape {
    /// The power this water loses within `radius` of `at` as it breaks, at
    /// `seconds`: a river to its bed and in its falls, a sea in the surf on its
    /// shore, wave by wave. Still water, and a sea away from its shore, lose
    /// none.
    pub fn breaking(&self, position: Vec3, at: Vec3, radius: f32, seconds: f64) -> Breaking {
        let mut lost = Breaking::default();
        match self {
            WaterShape::River(river) => river.breaking(at, radius, &mut lost),
            WaterShape::Sea {
                ocean,
                extent,
                shore: Some((shore, trains)),
                ..
            } if trains.amplitude > 0.0 => {
                let phase = Ocean::train_phase(trains, seconds);
                // The seabed's own samples, every one or every few: they stay
                // where they are as the point moves.
                let step = (radius / (12.0 * shore.cell)).ceil().max(1.0);
                let across = step * shore.cell;
                let from = (at.xz() - shore.origin - radius) / across;
                let to = (at.xz() - shore.origin + radius) / across;
                for z in from.y.ceil() as i32..=to.y.floor() as i32 {
                    for x in from.x.ceil() as i32..=to.x.floor() as i32 {
                        let p = shore.origin + Vec2::new(x as f32, z as f32) * across;
                        let Some(bed) = shore.sample(p).filter(|bed| bed.depth > 0.0) else {
                            continue;
                        };
                        if Self::in_extent(*extent, position, p.x.into(), p.y.into()).is_none() {
                            continue;
                        }
                        let depth = bed.depth;
                        let wave = ocean.shoaling(Some(bed), trains, phase);
                        // A bore's: ρ g f H³ / 4d over each metre of the bed
                        // (Battjes and Janssen 1978), lost where its front is.
                        let height = 2.0 * wave.amplitude;
                        let often = trains.omega / std::f32::consts::TAU;
                        let mean = 0.25 * Breaking::DENSITY * GRAVITY * often * wave.breaking
                            * (height * height * height / depth);
                        let front = 1.0 + og_core::math::sin_cos(wave.phase).0;
                        let off = Vec3::new(p.x, position.y, p.y) - at;
                        lost.add(mean * across * across * front * front / 1.5, off, radius);
                    }
                }
            }
            _ => {}
        }
        lost
    }

    /// Whether `world"""),
("use crate::ocean::{Coast, Ocean, Shore, ShoreTrains, SurfacePoint};","use crate::ocean::{Coast, GRAVITY, Ocean, Shore, ShoreTrains, SurfacePoint};"),
("use og_core::glam::{DVec2, DVec3, Quat, Vec2, Vec3};","use og_core::glam::{DVec2, DVec3, Quat, Vec2, Vec3, Vec3Swizzles};"),
])
ed('crates/og-env/src/river/shallow.rs',[
("""    pub(super) fn is_outfall(&self""","""    /// The power the bed takes from the water of cell `i`, over its density
    /// (m⁵/s³).
    pub(super) fn lost(&self, i: usize) -> f32 {
        let speed = self.cells[i].velocity().length();
        self.beds[i].drag * self.beds[i].area * speed * speed * speed
    }

    /// The middle of what of cell `i` holds water.
    pub(super) fn middle(&self, i: usize) -> Vec2 {
        self.beds[i].middle
    }

    pub(super) fn is_outfall(&self"""),
])
ed('crates/og-env/src/river.rs',[
("""    /// How high this river's end stands where it runs into `other`: as far
""","""    /// Add to `lost` the power its water loses within `radius` of `at`: to the
    /// bed of each solved reach, and over each fall, where it lands.
    pub(crate) fn breaking(&self, at: Vec3, radius: f32, lost: &mut Breaking) {
        let near = |lo: Vec2, hi: Vec2| at.xz().distance(at.xz().clamp(lo, hi)) < radius;
        let (lo, hi) = self.bounds_xz();
        if !near(lo, hi) {
            return;
        }
        for channel in &self.channels {
            let datum = self.points[channel.segments.start].y;
            for (i, cell) in channel.grid.cells.iter().enumerate() {
                let middle = channel.grid.middle(i) + self.grid_origin;
                if cell.depth > 0.0 && middle.distance_squared(at.xz()) < radius * radius {
                    let off = Vec3::new(middle.x, datum + cell.bed + cell.depth, middle.y) - at;
                    lost.add(Breaking::DENSITY * channel.grid.lost(i), off, radius);
                }
            }
        }
        for fall in self.falls() {
            if fall.foot.distance_squared(at) < radius * radius {
                let flow = self.outflow(fall.point).map(|(flow, _)| flow);
                let flow = flow.unwrap_or_else(|| fall.discharge()).max(0.0);
                let power = Breaking::DENSITY * 9.81 * flow * fall.drop();
                lost.add(power, fall.foot - at, radius);
            }
        }
    }

    /// How high this river's end stands where it runs into `other`: as far
"""),
("""mod channel;
""","""use crate::water::Breaking;

mod channel;
"""),
])
ed('crates/og-env/src/lib.rs',[("pub use water::WaterShape;","pub use water::{Breaking, WaterShape};")])
ed('crates/og-physics/src/water/body.rs',[
("""    /// Effective column depth (m) beneath""","""    /// The power it loses within `radius` of `at` as it breaks
    /// ([`WaterShape::breaking`]).
    pub fn breaking(&self, at: Vec3, radius: f32, seconds: f64) -> og_env::Breaking {
        self.shape.breaking(self.position, at, radius, seconds)
    }

    /// Effective column depth (m) beneath"""),
])
f='crates/og-runtime/src/bind/physics_ext/environment.rs'
s=open('/tmp/wl/'+f).read()
s+='''
/// `og.physics.breakingWater`: the power every og.Water loses near the point
/// as it breaks, and the middle of where it does.
pub fn og_physics_breaking_water(
    world: u32,
    point: &[u8],
    radius: f64,
) -> Result<Option<crate::wire::BreakingWater>, String> {
    (|| {
        let eng = engine(world)?;
        let point: Vec3 = wire::decode(Some(point), "point")?;
        if !point.is_finite() {
            return Err("point is not finite".to_string());
        }
        let radius = radius as f32;
        if !(radius.is_finite() && radius > 0.0) {
            return Err(format!("radius is {radius}; it must be above 0"));
        }
        let r = Reader::of(&eng, world)?;
        let seconds = r.time().elapsed();
        let mut lost = og_env::Breaking::default();
        for body in waters_cached(&eng, &r)?.iter() {
            let more = body.breaking(point, radius, seconds);
            lost.power += more.power;
            lost.moment += more.moment;
        }
        Ok((lost.power > 0.0).then(|| crate::wire::BreakingWater {
            power: lost.power,
            point: point + lost.moment / lost.power,
        }))
    })()
}
'''
open('/tmp/wl/'+f,'w').write(s)
ed('crates/og-runtime/src/bind.rs',[("og_physics_water,\n        og_physics_water_height,","og_physics_water,\n        og_physics_water_height, og_physics_breaking_water,")])
ed('crates/og-runtime/src/bind/physics_ext.rs',[("pub use environment::{og_physics_water, og_physics_water_height};","pub use environment::{\n    og_physics_breaking_water, og_physics_water, og_physics_water_height,\n};")])
ed('crates/og-runtime/src/host/host_impl/simulation.rs',[("""            fn og_physics_water_height(
""","""            fn og_physics_breaking_water(
                &self,
                world: u32,
                point: Self::Bytes,
                radius: f64,
            ) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_physics_breaking_water(
                    world, &point, radius,
                ))
            }
            fn og_physics_water_height(
""")])
f='/tmp/wl/crates/og-api/api/physics_water.rs'; s=open(f).read()
s=s.rstrip('\n')+'''

/// The water breaking near a point (og.physics.breakingWater).
pub struct BreakingWater {
    /// The power it loses there, in watts: a brook tens a metre, a rapid thousands, a fall 9.81 kW for each cubic metre a second and metre it drops. What is lost farther from the point counts less, none at `radius`, so nothing starts or stops at once as the point moves.
    pub power: f32,
    /// The middle of where it is lost: where the sound comes from.
    #[og::unit(m)]
    #[og::worldspace(world)]
    pub point: Vector3,
}

/// How hard the world's water breaks near a point and where: rivers over their beds and in their falls, by the water they carry this tick (a flood is louder, a dry river silent), and the surf on an og.Sea's shore, rising and falling with each wave. For the sound of water: turn a live synth's knobs or a loop's volume with it (loudness goes with the square root of the power) and put the og.AudioSource at `point`. Ask at the listener, or at a fall and a rapid each with its own radius to hear them apart.
/// Inside a system reads what og.physics.water does.
#[og::aliases(
    "river sound, waterfall sound, surf sound, wave sound, water loudness, rapids noise, breaking waves, water ambience"
)]
#[og::returns("Null where no water breaks within `radius`: still water, and the open sea.")]
pub fn breakingWater(
    /// The world.
    world: World,
    /// The point, in world space, in metres.
    point: Vector3,
    /// How far from the point it is heard.
    #[og::unit(m)]
    radius: f32,
) -> Result<Option<BreakingWater>> {
}
'''
open(f,'w').write(s)
