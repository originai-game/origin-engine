//! Systems the engine ships as TypeScript: game-level code, listed explicitly in GameDesc.systems like the game's own, so the schedule (and dump_world) shows them and nothing runs that the game did not ask for.
#![og::module(systems, core(cameras))]

/// Camera controllers in order: og.orbitCamera, og.followCamera, og.follow2D, og.firstPersonCamera, og.panCamera, og.framingCamera. Each drives og.Camera (or `vcam`'s Transform) when its component is present: `systems: [...og.systems.cameras, ...yours]`. All but og.panCamera run in the late phase (SystemDesc.phase), after og.physics, so the view sits at the tick's final pose of what it follows; a game system that reads their state (an orbit's azimuth for movement) sees the previous tick's, the view on screen.
#[og::value]
pub const cameras: List<System> = value;

/// og.viewportFit alone: each tick it keeps at least a 4:3 play area across on a narrow (portrait) viewport by zooming og.Camera out, an orthographic camera fully (zoom = aspect / (4/3)), a perspective one no further than its vertical field of view reaching 75° and never under 0.72; at 4:3 or wider the zoom is 1. Usage: `systems: [...og.systems.viewportFit, ...yours]`, or og.systems.rig, which ends with it.
#[og::value]
pub const viewportFit: List<System> = value;

/// A view rig's systems (og.rig.attach), in order: og.systems.cameras, then og.viewportFit. Usage: `systems: [...og.systems.rig, ...yours]`.
#[og::value]
pub const rig: List<System> = value;

/// Combat systems in order: og.combatIndex (lists og.Attack), og.combat (applies HitEvents and steps attacks), and og.projectiles (integrates Projectile velocity, gravity and lifetimeTicks). Usage: `systems: [...og.systems.combat, ...yours]`.
#[og::value]
pub const combat: List<System> = value;

/// The interaction systems, in order: og.interactors, og.toggles and og.doors (list each kind) and og.interact (each interactor's focus, hold and use, then plates, then doors and their links). Idle without those records. Usage: `systems: [...og.systems.interact, ...yours]`.
#[og::value]
pub const interact: List<System> = value;

/// The inventory systems, in order: og.containers and og.pickups (list each kind) and og.inventory (places each container's missing slots, then each og.Pickup into the og.Collector inside its sensor). Idle without those records. Usage: `systems: [...og.systems.inventory, ...yours]`.
#[og::value]
pub const inventory: List<System> = value;

/// The ability systems, in order: og.abilityList, og.statList, og.statusList, og.modifierList, then og.abilities (charges, locks and presses, then statuses merged and counted down, then stats' values). Idle without those records. Usage: `systems: [...og.systems.abilities, ...yours]`.
#[og::value]
pub const abilities: List<System> = value;

/// The cast systems, in order: og.castList (lists og.Cast) and og.cast (each cast's start, flight and landing, with og.CastHit). Idle without those records. Usage: `systems: [...og.systems.cast, ...yours]`.
#[og::value]
pub const cast: List<System> = value;
