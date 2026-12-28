//! The record og.systems.exhaust carries out: an og.Exhaust on the end of a car's tail pipe burns a flame there at full throttle and pops when the driver shifts up or lifts off, from two composed effects of the game's own (file:vfx). Nothing burns until a game puts one on: a family car has none.
#![og::module(exhaust, core(Exhaust))]

/// A tail pipe that spits fire: put it on an entity at the pipe's end, under the og.Vehicle's entity and with its +Z out of the pipe. While the driver holds the throttle past `throttle` with the engine past `revs`, `flame` burns there, the more the further it is pressed; when a gear changes under those revs, or the driver lifts off after such a pull, `backfire` plays once. Both follow the pipe. `og api show file:vfx` has two to start from, `exhaust-flame` and `exhaust-backfire`. The engine's revs are og.Vehicle.rpm over maxRpm with model `drivetrain`; an `arcade` car has no gears, its speed over maxSpeed stands for them and it pops only as the driver lifts off. Seconds are og.Time's scaled ones, so a pause holds it and a replay repeats it.
#[og::aliases(
    "exhaust flame, exhaust flames, exhaust fire, backfire, tail pipe flame, afterburn, anti-lag, turbo pop, car flames, muffler"
)]
#[og::component]
pub struct Exhaust {
    /// The effect that burns while the throttle is held (og.load.vfx), one with `looping` or `sustain`. Its og.Vfx.amount follows `lit`. 0 none.
    pub flame: VfxAsset,
    /// The effect of one pop (og.load.vfx): a torn flash, sparks, a bang. 0 none: `pops` still counts, for a sound alone.
    pub backfire: VfxAsset,
    /// The throttle it burns from (og.Vehicle.throttle).
    #[og::default(0.85)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::tunable]
    pub throttle: f32,
    /// The revs it burns and pops from, as a share of the most.
    #[og::default(0.6)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::tunable]
    pub revs: f32,
    /// Pops as a gear changes (model `drivetrain`).
    #[og::default(true)]
    pub onShift: bool,
    /// Pops as the driver lifts off after a pull.
    #[og::default(true)]
    pub onLift: bool,
    /// The least time from one pop to the next.
    #[og::default(0.25)]
    #[og::min(0)]
    #[og::unit(s)]
    #[og::tunable]
    pub rest: f32,
    /// The size of its effects (og.Vfx.scale).
    #[og::default(1)]
    #[og::min(0)]
    pub scale: f32,
    /// Multiplies its effects' colour (og.Vfx.tint). The two effects of `file:vfx` look alike by day and at night at 1.
    #[og::default(1, 1, 1)]
    pub tint: Color,
    /// Written: how much it burns, 0 to 1.
    #[og::readonly]
    pub lit: f32,
    /// Written: how often it has popped: a bang for each, where the effect has no sound of its own.
    #[og::readonly]
    pub pops: u32,
    /// Written: the entity playing `flame`, or 0.
    #[og::weak]
    #[og::readonly]
    pub burning: Entity,
    /// Written: it has burnt since the driver last lifted off.
    #[og::readonly]
    pub hot: bool,
    /// Written: the gear of the tick before.
    #[og::readonly]
    pub gear: i32,
    /// Written: seconds until it may pop again.
    #[og::unit(s)]
    #[og::readonly]
    pub wait: f32,
}
