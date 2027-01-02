//! Systems the engine ships as TypeScript: game-level code, listed explicitly in GameDesc.systems like the game's own, so the schedule (and dump_world) shows them and nothing runs that the game did not ask for.
#![og::module(systems, core(cameras))]

/// Camera controllers in order: og.orbitCamera, og.followCamera, og.follow2D, og.firstPersonCamera, og.panCamera, og.framingCamera. Each drives og.Camera (or the shot `vcam`) when its component is present: `systems: [...og.systems.cameras, ...yours]`. All but og.panCamera run in the late phase (SystemDesc.phase), after og.physics, so the view sits at the tick's final pose of what it follows; a game system that reads their state (an orbit's azimuth for movement) sees the previous tick's, the view on screen.
#[og::value]
pub const cameras: List<System> = value;

/// og.viewportFit alone: sets og.Camera.viewportFit to `keep4By3` so presentation extraction keeps at least a 4:3 play area across on narrow (portrait) viewports without mutating ECS state. Usage: `systems: [...og.systems.viewportFit, ...yours]`, or og.systems.rig, which ends with it.
#[og::value]
pub const viewportFit: List<System> = value;

/// A view rig's systems (og.rig.attach), in order: og.systems.cameras, then og.viewportFit. Usage: `systems: [...og.systems.rig, ...yours]`.
#[og::value]
pub const rig: List<System> = value;

/// Combat systems in order: og.combat (applies HitEvents, Guard/Parry/Poise, knockback and steps attacks) and og.projectiles (integrates Projectile velocity, gravity and lifetimeTicks). Usage: `systems: [...og.systems.combat, ...yours]`.
#[og::value]
pub const combat: List<System> = value;

/// The interaction system: og.interact (each interactor's focus, hold and use, smart-object claim, plates, doors and their links). Idle without those records. Usage: `systems: [...og.systems.interact, ...yours]`.
#[og::value]
pub const interact: List<System> = value;

/// The climbing system: og.climb (each og.Climber over low walls, onto ledges and up and down og.Ladders, its hands and feet on their edges and rungs). Idle without that record. List it after the systems that move the character. Usage: `systems: [...yours, ...og.systems.climb]`.
#[og::value]
pub const climb: List<System> = value;

/// The reaction system: og.reaction (each og.Reaction's flinch at a blow, its fall as a ragdoll and how it gets up). Idle without that record. List it last, after combat and whatever moves the character. Usage: `systems: [...og.systems.combat, ...yours, ...og.systems.reaction]`.
#[og::value]
pub const reaction: List<System> = value;

/// The swimming system: og.swim (each og.Swimmer afloat where the water is over its shoulders, treading water or crawling). Idle without that record. List it after the systems that move the character and og.systems.climb. Usage: `systems: [...yours, ...og.systems.climb, ...og.systems.swim]`.
#[og::value]
pub const swim: List<System> = value;

/// The inventory system: og.inventory (places each container's missing slots, then moves each og.Pickup into the og.Collector inside its sensor). Idle without those records. Usage: `systems: [...og.systems.inventory, ...yours]`.
#[og::value]
pub const inventory: List<System> = value;

/// The ability system: og.abilities (charges, locks, cast/channel phases, tag gating, statuses merged and counted down, and stats' values). Idle without those records. Usage: `systems: [...og.systems.abilities, ...yours]`.
#[og::value]
pub const abilities: List<System> = value;

/// The cast system: og.cast (each cast's start, flight and landing, with og.CastHit). Idle without those records. Usage: `systems: [...og.systems.cast, ...yours]`.
#[og::value]
pub const cast: List<System> = value;

/// The exhaust system: og.exhaust (each og.Exhaust's flame under throttle and its pops). Idle without that record. Usage: `systems: [...og.systems.exhaust, ...yours]`.
#[og::value]
pub const exhaust: List<System> = value;

/// The encounter systems in order: og.respawn (each og.Respawn's checkpoint, wait and return) and og.encounter (waves, places, pace, goals, victory and defeat). Idle without those records. Usage: `systems: [...og.systems.combat, ...og.systems.encounter, ...yours]`.
#[og::value]
pub const encounter: List<System> = value;
