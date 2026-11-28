//! The records og.systems.combat carries out: an og.Attack plays og.AttackMove entities tick by tick (startup, active, recovery), drives its og.HitVolume entities in the active window, and takes an og.AttackLink when its input action's buffered press lands in the link's window (og.input.consume); an og.HitEvent of a move's swing or an og.Projectile takes its damage from the target's og.Health, unless its og.Hurt says it is invulnerable, and is reported as og.Damaged and, once, og.Died. Every number is the game's: a zero window, damage or invulnerability does nothing.
#![og::module(combat)]

/// Where an og.Attack is in its move.
pub enum AttackPhase {
    /// No move.
    idle,
    /// Before the move's active window.
    startup,
    /// In its active window: its hit volumes strike.
    active,
    /// After the active window, until the move ends.
    recovery,
}

/// An AttackPhase field: the variant's index.
#[og::column(array = Uint32Array, stride = 1, value = AttackPhase)]
pub struct AttackPhase;

/// An attacker's moves, played by og.systems.combat: `move` advances a tick each tick time moves (none in a hit stop) and ends after its startup, active and recovery ticks. While idle, a buffered press of a `starters` link's action starts its move; while a move plays, one of the move's links whose window holds `tick` does. Each start counts a `swing`, written with `active` and `owner` to the `volumes` the move's mask names.
#[og::aliases(
    "attack state machine, combo state, melee attacker, fighting game moves, attack frames, cancel window"
)]
#[og::component]
pub struct Attack {
    /// The og.AttackMove playing (0: idle). Write 0 to stop it (a dodge out of a cancel window); start one with `next`.
    pub r#move: Entity,
    /// An og.AttackMove to start at the next run whatever the windows (an AI's choice, a scripted move); cleared once taken. A staggered attacker drops it.
    pub next: Entity,
    /// Written: ticks since the move started (0 its first).
    #[og::readonly]
    pub tick: u32,
    /// Written: where in the move it is.
    #[og::readonly]
    pub phase: AttackPhase,
    /// Written: how many moves it has started, written to its hit volumes' `swing`, so each move strikes a target once.
    #[og::readonly]
    pub swing: u32,
    /// Written: the og.AttackMove the current swing started, kept after it ends or is cut: a hit is read the tick after it struck, and takes this move's damage.
    #[og::readonly]
    pub swingMove: Entity,
    /// Written: idle, or within the move's cancel window (og.AttackMove.cancelOpen to cancelClose): what a dodge or a jump checks before it writes `move` 0.
    #[og::readonly]
    pub cancelable: bool,
    /// The og.AttackLink entities taken while idle, in order (their windows are not read).
    pub starters: List<Entity, 8>,
    /// The og.HitVolume entities its moves drive: bit i of og.AttackMove.volumes is volumes[i].
    pub volumes: List<Entity, 8>,
}

/// One move's frame data, on an entity of its own that any og.Attack may play: its windows in ticks, its damage, the hit volumes it uses and the links out of it. All zero is no move: a link to it is never taken.
#[og::aliases(
    "attack data, move frame data, startup active recovery, hitbox timing, attack definition"
)]
#[og::component]
pub struct AttackMove {
    /// Ticks before its active window.
    #[og::min(0)]
    #[og::tunable]
    pub startup: u32,
    /// Ticks its hit volumes strike.
    #[og::min(0)]
    #[og::tunable]
    pub active: u32,
    /// Ticks after the active window before it ends.
    #[og::min(0)]
    #[og::tunable]
    pub recovery: u32,
    /// What a hit of its swing takes from the target's og.Health; 0 takes nothing.
    #[og::min(0)]
    #[og::tunable]
    pub damage: f32,
    /// Which of og.Attack.volumes strike in its active window, as bits (bit 0 is volumes[0]); 0 strikes with none.
    pub volumes: u32,
    /// The first tick (from its start) of its cancel window, when og.Attack.cancelable holds.
    #[og::min(0)]
    pub cancelOpen: u32,
    /// The tick its cancel window closes; at or before cancelOpen, there is none.
    #[og::min(0)]
    pub cancelClose: u32,
    /// The og.AttackLink entities followed out of it, in order: the first whose window holds the tick and whose action has a buffered press is taken.
    pub links: List<Entity, 8>,
}

/// A way from one move to another: a press of `action` buffered (og.input.consume) while the move it leaves is at a tick in [open, close) starts `to`. A press before the window waits in the action's buffer (ActionDesc.bufferTicks) and is taken the tick the window opens; one after it closes does not chain.
#[og::aliases("combo link, chain, cancel into, follow-up attack, combo route")]
#[og::component]
pub struct AttackLink {
    /// The input action whose press takes it (og.input.defineAction's name).
    pub action: str<32>,
    /// The og.AttackMove it starts.
    pub to: Entity,
    /// The first tick (from the start of the move it leaves) it can be taken.
    #[og::min(0)]
    pub open: u32,
    /// The tick it can no longer be taken; at or before open, never (a starter's window is not read).
    #[og::min(0)]
    pub close: u32,
}

/// A shot's damage beside its og.HitVolume, without an og.Attack: leave the volume's `owner` 0, so each projectile strikes a target once. A hit takes `damage` under the target's og.Hurt, as a move's does. Only a strike that takes damage counts in `struck`: a target without og.Health (a graze volume), a dead one, one in its i-frames or its `shooter` lets it pass. Once `struck` reaches `pierce` og.systems.combat despawns it (with its descendants) before it strikes again. Moving it and a lifetime or range are the game's.
#[og::aliases(
    "bullet, shot, missile, bullet damage, piercing shot, shmup bullet, Unity projectile, Godot bullet Area2D"
)]
#[og::component]
pub struct Projectile {
    /// What each strike takes from the target's og.Health; 0 takes nothing, and is never spent.
    #[og::min(0)]
    #[og::tunable]
    pub damage: f32,
    /// Who fired it: og.Damaged.source and og.Died.source (the projectile itself when 0), and never struck by it. It may be despawned while its shots fly (an enemy killed with its bullets in the air): they keep striking, and the events name it as it was.
    #[og::weak]
    pub shooter: Entity,
    /// Strikes that take damage before it is spent: 1 for a bullet that stops at the first it hurts, 0 for one never spent (a beam).
    #[og::min(0)]
    #[og::tunable]
    pub pierce: u32,
    /// Written: its strikes that took damage.
    #[og::readonly]
    pub struck: u32,
}

/// What a target has left. og.systems.combat takes a hit's damage from `value` (never below 0) and sets `dead` when it reaches 0, sending og.Died once; it never heals. A dead target takes no more damage.
#[og::aliases("hit points, HP, life, health bar value, damageable")]
#[og::component]
pub struct Health {
    /// What is left.
    #[og::min(0)]
    #[og::tunable]
    pub value: f32,
    /// Set when `value` reached 0; write false (and a value) to revive it.
    pub dead: bool,
}

/// How a target takes a hit, beside its og.Health: for `invulnerableTicks` from a hit (its own tick first) further hits are ignored, for `staggerTicks` its og.Attack plays nothing (the move it played is cut), and og.Damaged carries a knockback of `knockback` away from the volume. A dodge's i-frames: write `invulnerableUntil`.
#[og::aliases(
    "invulnerability frames, i-frames, invincibility, hit stun, stagger, knockback, flinch"
)]
#[og::component]
pub struct Hurt {
    /// Ticks from a hit in which further hits are ignored; 0 ignores none.
    #[og::min(0)]
    #[og::tunable]
    pub invulnerableTicks: u32,
    /// The first tick it can be hurt again (hits read before it are ignored): written at a hit, and by a game for a dodge's i-frames.
    #[og::min(0)]
    pub invulnerableUntil: u32,
    /// Ticks from a hit in which its og.Attack plays nothing; 0 staggers not at all.
    #[og::min(0)]
    #[og::tunable]
    pub staggerTicks: u32,
    /// The first tick its og.Attack plays again: written at a hit.
    #[og::min(0)]
    pub staggeredUntil: u32,
    /// The speed og.Damaged.knockback carries, away from the striking volume; 0 is none (applying it is the game's: a velocity, a controller's addVelocity).
    #[og::min(0)]
    #[og::unit(mps)]
    #[og::tunable]
    pub knockback: f32,
}

/// A hit took damage from a target's og.Health: sent by og.systems.combat the tick it read the og.HitEvent, in event order.
#[og::aliases("on damage, took damage, hit landed, damage event, damage number")]
#[og::event]
pub struct Damaged {
    /// The entity with the og.Health.
    pub target: Entity,
    /// The attacker (og.HitEvent.owner), or the og.Projectile's shooter.
    pub source: Entity,
    /// The og.AttackMove whose swing it was; 0 for an og.Projectile.
    pub r#move: Entity,
    /// The attacker's swing (og.HitEvent.swing).
    pub swing: u32,
    /// The damage taken (the move's or the projectile's, whatever was left).
    pub amount: f32,
    /// What the target has left.
    pub health: f32,
    /// Where they met (og.HitEvent.point).
    #[og::unit(m)]
    #[og::worldspace(world)]
    pub point: Vector3,
    /// og.Hurt.knockback along the hit, away from the volume: zero without og.Hurt or a knockback.
    #[og::unit(mps)]
    pub knockback: Vector3,
}

/// A target's og.Health reached 0: sent once, the tick the hit was read (og.Health.dead is set).
#[og::aliases("on death, killed, health reached zero, death event")]
#[og::event]
pub struct Died {
    /// The entity with the og.Health.
    pub entity: Entity,
    /// The attacker whose hit it was, or the og.Projectile's shooter.
    pub source: Entity,
}

/// Every og.Attack entity in entity order, written by og.systems.combat's first system each tick for its second, which reads the others' records entity by entity (at most 1,024 attackers).
#[og::resource]
pub struct CombatAttackers {
    /// The attackers (og.systems.combat writes them; a game reads them).
    pub attackers: List<Entity, 1024>,
}
