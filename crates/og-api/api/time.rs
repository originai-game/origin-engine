//! Simulation time. Game code never reads the wall clock; it reads Time.
//! Time groups slow or freeze some entities and not others (a bullet-time enemy beside a player at full speed, a frozen boss, a paused UI diorama): put an entity in a group with og.TimeGroup and set the group's scale with og.time.setGroupScale or hold it with og.time.hitStopGroup. Physics stays on the global scale, and timelines and the UI keep their own pace.
//! Every time is counted from the integer tick rate and the tick, exact to f64.
#![og::module(time, core(Time))]

/// The fixed tick's clock. Every value is a function of the tick count, so a replay sees the same numbers. The world keeps the time scale in a second resource, og.TimeScale (`scale`, `hitStop`, and `elapsed`, which is scaledElapsed), set through og.time.setScale and og.time.hitStop; read og.Time, which carries all of it. The probe's `get:og.Time` answers every field here, as a system's `time` does; `set:og.TimeScale.scale=0.5` slows time from a script.
#[og::resource]
pub struct Time {
    /// Fixed steps taken since load.
    #[og::unit(ticks)]
    #[og::readonly]
    pub tick: u32,
    /// The length of one tick: exactly 1 / rate.
    #[og::unit(s)]
    #[og::readonly]
    pub dt: f64,
    /// Simulation time since load: tick / rate, exact to f64 (never a sum of steps).
    #[og::unit(s)]
    #[og::readonly]
    pub elapsed: f64,
    /// The tick rate, from GameDesc.tick.
    #[og::unit(hz)]
    #[og::readonly]
    pub rate: u32,
    /// Global slow motion, set with og.time.setScale: 1 is normal, 0.5 half speed, 0 stopped. Physics, animation, flipbooks and tweens advance by scaledDt; particles (og.ParticleSystem) and composed effects (og.Vfx) by scale alone, hit stop aside; the tick itself, the UI, input and the probe keep their pace.
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(10)]
    #[og::readonly]
    pub scale: f32,
    /// Ticks of hit stop left (og.time.hitStop): while above 0, scaledDt is 0 (particles and composed effects play on).
    #[og::unit(ticks)]
    #[og::readonly]
    pub hitStopTicks: u32,
    /// This tick's scaled length: 0 during a hit stop, else scale / rate, times the pace of the slow-motion elements playing (file.vfx). Move gameplay by it so slow motion and hit stop reach game code too.
    #[og::unit(s)]
    #[og::readonly]
    pub scaledDt: f64,
    /// Scaled seconds since load: the sum of every finished tick's scaledDt.
    #[og::unit(s)]
    #[og::readonly]
    pub scaledElapsed: f64,
}

/// Which time group the entity is in (0 to 15): its animation (og.anim, flipbooks, 2D skeletons), its scaled tweens and its og.nav agent advance by scaledDt times og.time.setGroupScale's scale for the group (0 in its hit stop), and its og.ParticleSystem's particles and og.Vfx effects (their events, sounds, sprites and particles alike, the parts an effect spawns joining its group) spawn, age and advance at the global scale times the group's (hit stop does not hold them). Physics stays on the global scale: a body in a slowed group falls at the world's pace. An entity without one is at the global pace.
#[og::component]
pub struct TimeGroup {
    /// The group, 0 to 15.
    #[og::max(15)]
    pub group: u32,
}

/// Each time group's own slow motion and hit stop on top of the global ones, set with og.time.setGroupScale and og.time.hitStopGroup (every group starts at 1, moving). Registered when a game first names og.TimeGroup or og.TimeGroups; a world that never names them keeps its saves and hash. Physics stays on the global scale (one solver steps every body together): slow a body with its velocity, or move it kinematically.
#[og::resource]
pub struct TimeGroups {
    /// Per group, its scale (0 to 10); past the list's length 1.
    pub scales: List<f32, 16>,
    /// Per group, its ticks of hit stop left (og.time.hitStopGroup, og.Vfx.timeGroups); past the list's length 0.
    #[og::readonly]
    pub hitStop: List<u32, 16>,
    /// Written by og.vfx: per group, the pace the slow-motion elements kept to it set; past the list's length 1.
    #[og::readonly]
    pub paces: List<f32, 16>,
}

/// Set the global time scale (slow motion): physics, og.anim, flipbooks, tweens, particles and composed effects (og.Vfx) advance by dt * scale from the system after the call, 0 pausing them all; systems may call it.
#[og::aliases(
    "slow motion, bullet time, time scale, Unity Time.timeScale, Godot Engine.time_scale, pause"
)]
#[og::returns("Refused outside 0..10.")]
pub fn setScale(
    /// The world.
    world: World,
    /// 0 to 10: 1 is normal speed.
    scale: f32,
) -> Result<Void> {
}

/// Freeze scaled time for `ticks` ticks from now (this tick included): physics, og.anim, flipbooks and scaled tweens hold while input, the UI, unscaled tweens, camera shake, particles and composed effects (og.Vfx: the hit's sparks fly through the freeze) keep moving. A longer hit stop in progress is never shortened. Typical values at 60 Hz: 2-3 ticks for a light hit, 4-6 medium, 8-12 heavy, 12-20 a finishing blow (paired with slow motion).
pub fn hitStop(
    /// The world.
    world: World,
    /// Ticks to hold.
    ticks: u32,
) -> Result<Void> {
}

/// Freeze one time group for `ticks` ticks from now (this tick included), while the rest of the world goes on: the attacker and the one struck hold, the crowd and the rain do not. What og.TimeGroup slows holds; physics stays on the global scale. A longer hit stop in progress is never shortened. Inside a system og.TimeGroups must be registered already (name og.TimeGroup or og.TimeGroups in a system's reads or writes, or call it once in setup).
#[og::returns("Refused for a group past 15, or inside a system before og.TimeGroups is registered.")]
pub fn hitStopGroup(
    /// The world.
    world: World,
    /// The group, 0 to 15.
    group: u32,
    /// Ticks to hold.
    ticks: u32,
) -> Result<Void> {
}

/// Set one time group's scale on top of the global one: 0.25 a quarter speed, 0 frozen, 1 the global pace. Entities with og.TimeGroup in it animate, tween and walk at the new pace from the system after the call; physics stays on the global scale. Outside a system the first call registers og.TimeGroups; inside one it must be registered already (name og.TimeGroup or og.TimeGroups in a system's reads or writes, or call it once in setup).
#[og::aliases(
    "local time scale, per-group slow motion, bullet time for some entities, freeze group, Godot process mode"
)]
#[og::returns(
    "Refused for a group past 15, a scale outside 0..10, or inside a system before og.TimeGroups is registered."
)]
pub fn setGroupScale(
    /// The world.
    world: World,
    /// The group, 0 to 15.
    group: u32,
    /// 0 to 10: 1 is the global pace.
    scale: f32,
) -> Result<Void> {
}

/// This tick's scaled length for an entity: scaledDt times its time group's scale (scaledDt for an entity in no group). Move an entity's own gameplay by it so a slowed group slows everything it does.
pub fn groupDt(
    /// The world.
    world: World,
    /// The entity.
    entity: Entity,
) -> f32 {
}
