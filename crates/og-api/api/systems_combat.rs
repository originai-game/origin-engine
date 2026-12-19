//! The records og.systems.combat carries out: an og.Attack plays og.AttackMove entities tick by tick (startup, active, recovery), drives its og.HitVolume entities in the active window, and takes an og.AttackLink when its input action's buffered press lands in the link's window (og.input.consume); an og.HitEvent of a move's swing or an og.Projectile takes its damage from the target's og.Health, unless its og.Hurt says it is invulnerable, and is reported as og.Damaged and, once, og.Died. Every number is the game's: a zero window, damage or invulnerability does nothing.
#![og::module(combat, core(Attack, Projectile, Health, Guard, Damaged, Died, Parried, PoiseBroken))]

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

/// A shot's damage beside its og.HitVolume, without an og.Attack: leave the volume's `owner` 0 so each shot strikes a target once. Optional `velocity`, `gravity` and `lifetimeTicks` are integrated by og.projectiles (zero does nothing); `stopOnCollider` despawns on solid walls without counting pierce.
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
    /// World velocity integrated each moving tick by og.projectiles; zero leaves motion to the game.
    #[og::unit(mps)]
    pub velocity: Vector3,
    /// Downward acceleration on velocity.y each moving tick; 0 applies none.
    #[og::unit(mps2)]
    #[og::tunable]
    pub gravity: f32,
    /// Moving ticks before og.projectiles despawns it; 0 never expires.
    #[og::min(0)]
    #[og::unit(ticks)]
    #[og::tunable]
    pub lifetimeTicks: u32,
    /// Despawn on striking a solid collider (og.HitEvent.hurt == 0) without counting pierce.
    pub stopOnCollider: bool,
    /// Written: moving ticks elapsed while lifetimeTicks > 0.
    #[og::unit(ticks)]
    #[og::readonly]
    pub ageTicks: u32,
}

/// What a target has left. og.systems.combat and og.combat.damage subtract from `value` (never below 0) and set `dead` at 0, sending og.Died once; og.combat.heal restores up to `max` when max > 0.
#[og::aliases("hit points, HP, life, health bar value, damageable")]
#[og::component]
pub struct Health {
    /// What is left.
    #[og::min(0)]
    #[og::tunable]
    pub value: f32,
    /// Upper bound for og.combat.heal; 0 leaves healing uncapped.
    #[og::min(0)]
    #[og::tunable]
    pub max: f32,
    /// Set when `value` reached 0; write false (and a value) or call og.combat.heal with revive to revive it.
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
    /// The first tick its og.Attack plays again: written at a hit or a parry, and by a game that staggers it otherwise. og.combat holds its og.NavAgent until then too (og.NavAgent.heldUntil).
    #[og::min(0)]
    pub staggeredUntil: u32,
    /// The speed og.Damaged.knockback carries, away from the striking volume; 0 is none.
    #[og::min(0)]
    #[og::unit(mps)]
    #[og::tunable]
    pub knockback: f32,
    /// og.combat pushes it with og.Damaged.knockback the tick after the hit: onto its og.CharacterController.addVelocity, else its og.PlatformerController.addVelocity, else its og.NavAgent.pushVelocity while og.nav drives it, else its og.Velocity.linear (default true). False leaves the push to the game, which reads og.Damaged.knockback.
    #[og::default(true)]
    pub applyKnockback: bool,
}

/// Guard, parry window, and poise/posture state on a combatant: while `blocking` is true, hits during `parryLeftTicks > 0` emit og.Parried (dealing 0 damage and staggering the attacker); other blocked hits scale damage by `damageScale` and drain `poise`, emitting og.PoiseBroken and staggering when poise reaches 0.
#[og::aliases("block, parry, shield, posture, poise, stagger bar, guard break")]
#[og::component]
pub struct Guard {
    /// Whether the entity is actively guarding/blocking.
    pub blocking: bool,
    /// Ticks of perfect-parry window granted when `blocking` transitions false -> true.
    #[og::min(0)]
    #[og::unit(ticks)]
    #[og::tunable]
    pub parryTicks: u32,
    /// Written: remaining ticks in the active parry window.
    #[og::unit(ticks)]
    #[og::readonly]
    pub parryLeftTicks: u32,
    /// Written: whether `blocking` was true on the previous tick.
    #[og::readonly]
    pub wasBlocking: bool,
    /// Fraction of damage taken through a non-parry block (0..1; default 0.25).
    #[og::default(0.25)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::tunable]
    pub damageScale: f32,
    /// Current poise / posture reserve.
    #[og::min(0)]
    #[og::tunable]
    pub poise: f32,
    /// Maximum poise / posture reserve (0 disables poise break).
    #[og::min(0)]
    #[og::tunable]
    pub maxPoise: f32,
    /// Poise regenerated per second while not broken.
    #[og::min(0)]
    #[og::tunable]
    pub poiseRegen: f32,
    /// Stagger ticks applied when poise reaches 0.
    #[og::default(30)]
    #[og::min(0)]
    #[og::unit(ticks)]
    #[og::tunable]
    pub poiseBreakTicks: u32,
    /// The og.HitVolume or og.HurtVolume entity it guards with (the blade, the shield). With one, a hit volume's guarded strike is reported where the two meet: og.Parried.point and a blocked hit's og.Damaged.point are the point of this volume's shape (a capsule about its axis, a sphere about its centre, a box's centre) nearest the striking volume's, as both stand when og.systems.combat resolves the hit. 0, a volume that is gone, or scripted damage (og.combat.damage) leaves the point where the strike met the body.
    pub volume: Entity,
}

/// A combatant's guard parried an incoming strike during its parry window.
#[og::event]
pub struct Parried {
    /// The defender who parried.
    pub target: Entity,
    /// The parried attacker.
    pub attacker: Entity,
    /// Where the strike was met: on og.Guard.volume when the guard has one, else where it met the body.
    #[og::unit(m)]
    #[og::worldspace(world)]
    pub point: Vector3,
}

/// A combatant's poise/posture broke (reached 0).
#[og::event]
pub struct PoiseBroken {
    /// The guard-broken entity.
    pub entity: Entity,
    /// The attacker who broke its poise.
    pub source: Entity,
}

/// A hit took damage from a target's og.Health: sent by og.systems.combat or og.combat.damage.
#[og::aliases("on damage, took damage, hit landed, damage event, damage number")]
#[og::event]
pub struct Damaged {
    /// The entity with the og.Health.
    pub target: Entity,
    /// The attacker (og.HitEvent.owner), the og.Projectile's shooter, or CombatDamageDesc.source.
    pub source: Entity,
    /// The og.AttackMove whose swing it was; 0 for a projectile or scripted damage.
    pub r#move: Entity,
    /// The attacker's swing (og.HitEvent.swing); 0 for non-swing damage.
    pub swing: u32,
    /// The damage taken.
    pub amount: f32,
    /// What the target has left.
    pub health: f32,
    /// Where they met (og.HitEvent.point or CombatDamageDesc.point); on og.Guard.volume for a blocked hit of a guard that has one.
    #[og::unit(m)]
    #[og::worldspace(world)]
    pub point: Vector3,
    /// og.Hurt.knockback opposite the hit normal: zero without og.Hurt or a knockback.
    #[og::unit(mps)]
    pub knockback: Vector3,
    /// Hit-zone identifier from og.HitEvent.zone (0 for default/body).
    pub zone: u32,
    /// Damage over time (CombatDamageDesc.overTime), not a blow: what flinches, flashes or shakes at a hit can leave it be.
    pub overTime: bool,
}

/// A target's og.Health reached 0: sent once when og.Health.dead transitions from false to true.
#[og::aliases("on death, killed, health reached zero, death event")]
#[og::event]
pub struct Died {
    /// The entity with the og.Health.
    pub entity: Entity,
    /// The attacker, projectile shooter, or CombatDamageDesc.source.
    pub source: Entity,
}

/// Parameters for og.combat.damage.
#[og::desc]
pub struct CombatDamageDesc {
    /// The target carrying og.Health.
    pub target: Entity,
    /// Damage to subtract; 0 does nothing.
    #[og::min(0)]
    pub amount: f32,
    /// Source reported on og.Damaged and og.Died; 0 for none.
    pub source: Entity,
    /// Optional og.AttackMove; 0 for hitscan, hazard or scripted damage.
    pub r#move: Entity,
    /// Optional swing counter; 0 for non-swing damage.
    pub swing: u32,
    /// World impact point reported on og.Damaged.point.
    #[og::unit(m)]
    pub point: Vector3,
    /// Normal from target towards impact (og.Hurt.knockback pushes opposite it); zero applies no knockback.
    pub normal: Vector3,
    /// A strike nothing stops: it ignores og.Hurt.invulnerableUntil and og.Guard. It still staggers, pushes and leaves i-frames as a blow does.
    pub bypassInvulnerability: bool,
    /// Damage over time (a burn's bite, a poison's tick, standing in a hazard) rather than a blow: it takes health past og.Guard and og.Hurt's i-frames, and leaves no i-frames, stagger or knockback behind, so what burns can still act and still be struck. og.Damaged.overTime reports it.
    pub overTime: bool,
}

/// Parameters for og.combat.heal.
#[og::desc]
pub struct HealDesc {
    /// The target carrying og.Health.
    pub target: Entity,
    /// Health to restore; 0 does nothing.
    #[og::min(0)]
    pub amount: f32,
    /// Clear og.Health.dead and revive a dead target when true.
    pub revive: bool,
}

/// Apply damage to a target's og.Health under og.Hurt (i-frames, stagger, knockback) and og.Guard (a block spends poise, a parry answers with og.Parried and can stagger the source, spent poise with og.PoiseBroken), emitting og.Damaged and once og.Died.
#[og::aliases("deal damage, hurt entity, apply damage, hitscan damage, hazard damage")]
#[og::host(false)]
#[og::writes(Health, Hurt, Guard, Damaged, Parried, PoiseBroken, Died)]
#[og::returns("True when damage was taken; false when amount is 0, dead, missing og.Health or invulnerable.")]
pub fn damage(
    /// The world.
    world: World,
    /// The damage parameters.
    desc: CombatDamageDesc,
) -> Result<bool> {
}

/// Restore health to a target's og.Health, clamped to og.Health.max when max > 0.
#[og::aliases("heal entity, restore health, revive")]
#[og::host(false)]
#[og::writes(Health)]
#[og::returns("Health actually restored (0 when dead without revive, missing og.Health, or already at max).")]
pub fn heal(
    /// The world.
    world: World,
    /// The heal parameters.
    desc: HealDesc,
) -> Result<f32> {
}
