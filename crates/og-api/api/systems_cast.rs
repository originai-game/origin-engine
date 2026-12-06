//! The records og.systems.cast carries out: an og.Cast is one cast of a spell, a shot or a thrown thing as three composed effects in a chain (file:vfx): `cast` plays where it starts, `travel` flies from there to its target, and `impact` plays where it lands, with og.CastHit sent on the tick it lands. Spawn an entity with og.Transform (where it starts) and og.Cast and the chain runs to its end, then the entity despawns. It is the look and the timing of a hit that is already decided (a turn-based spell, a card's attack, a homing bolt); a shot that may miss is an og.Projectile with an og.Vfx on it.
#![og::module(cast, core(Cast, CastHit, CastEntities))]

/// One cast: `cast` plays at the entity's og.Transform (a root entity's) on the tick it is first seen; after `delay` seconds `travel` leaves from there towards `target` (or `to`) at `speed`, rising by `arc` on the way; where it arrives `impact` plays, og.CastHit is sent, `travel` stops (its particles live out) and the entity despawns. Seconds are og.Time's scaled seconds, so a pause holds it and a replay repeats it.
#[og::aliases(
    "spell cast, cast travel impact, projectile effect chain, homing bolt, fireball, magic missile, skill effect, Unity VFX projectile hit, SakugaFX Cast"
)]
#[og::component]
pub struct Cast {
    /// The effect at the start (og.load.vfx): a muzzle flash, a charge. 0 none.
    pub cast: VfxAsset,
    /// The effect that flies, turned to face its way (+Z forward): usually a looping one. 0 none: the cast still travels, unseen.
    pub travel: VfxAsset,
    /// The effect where it lands, turned as the travel was. 0 none.
    pub impact: VfxAsset,
    /// Who it flies to: the entity's og.Transform position (a root entity's) plus `aim`, followed while it moves. 0, or once it is gone: `to`.
    #[og::weak]
    pub target: Entity,
    /// Where it flies to without a target. Written while a target lives: the point last aimed at, so a target that dies mid-flight is still reached where it stood.
    #[og::unit(m)]
    #[og::worldspace(world)]
    pub to: Vector3,
    /// Added to the target's position: its chest, its head.
    #[og::unit(m)]
    #[og::worldspace(none)]
    pub aim: Vector3,
    /// How fast it flies.
    #[og::default(12)]
    #[og::min(0.01)]
    #[og::unit(mps)]
    #[og::tunable]
    pub speed: f32,
    /// How high it rises at the middle of its way (a lobbed flask, an arrow's arc); 0 flies straight.
    #[og::unit(m)]
    #[og::tunable]
    pub arc: f32,
    /// Seconds between `cast` starting and `travel` leaving: the wind-up.
    #[og::min(0)]
    #[og::unit(s)]
    #[og::tunable]
    pub delay: f32,
    /// The size of its three effects (og.Vfx.scale).
    #[og::default(1)]
    #[og::min(0)]
    pub scale: f32,
    /// Written: begun (`cast` played, `from` taken).
    #[og::readonly]
    pub begun: bool,
    /// Written: seconds since it began.
    #[og::unit(s)]
    #[og::readonly]
    pub elapsed: f32,
    /// Written: where it started.
    #[og::unit(m)]
    #[og::readonly]
    #[og::worldspace(world)]
    pub from: Vector3,
    /// Written: where it is on the straight way, before `arc` lifts it.
    #[og::unit(m)]
    #[og::readonly]
    #[og::worldspace(world)]
    pub at: Vector3,
    /// Written: the entity playing `travel`, moved with it; 0 before it leaves or without one.
    #[og::weak]
    #[og::readonly]
    pub flying: Entity,
}

/// A cast landed: sent on the tick it arrives, as `impact` starts. Read in the tick after, like every event; a replay sends the same. Apply the hit here (og.combat.damage, a card's effect).
#[og::event]
pub struct CastHit {
    /// The og.Cast's entity (despawned by the time this is read).
    pub cast: Entity,
    /// Its target, or 0.
    pub target: Entity,
    /// Where it landed.
    #[og::unit(m)]
    #[og::worldspace(world)]
    pub point: Vector3,
    /// The way it was flying (unit length).
    #[og::worldspace(none)]
    pub direction: Vector3,
    /// The entity playing `impact`, or 0.
    pub impact: Entity,
}

/// Every og.Cast in entity order, written by og.castList each tick for og.cast, which reads and writes the rest entity by entity.
#[og::resource]
pub struct CastEntities {
    /// The casts (at most 1,024).
    pub casts: List<Entity, 1024>,
}
