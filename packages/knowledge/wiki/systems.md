<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

# The `systems` module

Systems the engine ships as TypeScript: game-level code, listed explicitly in GameDesc.systems like the game's own, so the schedule (and dump_world) shows them and nothing runs that the game did not ask for.

- **TypeScript**: functions are none at module level (its members live on the types below); components, resources and events are tokens on `og`.
- **Publish builds**: kept (members may override).
- **Core** (what most games use): `og.systems.cameras`; 4 more are advanced (`og api show systems --all`).
- **Index**: [every module](index.md).

```rust
//! Systems the engine ships as TypeScript: game-level code, listed explicitly in GameDesc.systems like the game's own, so the schedule (and dump_world) shows them and nothing runs that the game did not ask for.
#![og::module(systems, core(cameras))]
  // declarations follow, each on its own page
```

<sub>Module `systems` line 1</sub>

## Contents

| Name | Kind | Signature | Summary |
|---|---|---|---|
| [`og.systems.cameras`](#value-cameras) | value |  | The camera controllers, in order: og.orbitCamera, og.followCamera, og.follow2D and og.framingCamera, one per component of the name. |
| [`og.systems.combat`](#value-combat) | value |  | The combat systems, in order: og.combatIndex (lists every og.Attack) and og.combat (last tick's hits as damage, then each og.Attack's move, links and hit volumes). |
| [`og.systems.interact`](#value-interact) | value |  | The interaction systems, in order: og.interactors, og.toggles and og.doors (list each kind) and og.interact (each interactor's focus, hold and use, then plates, then doors and their links). |
| [`og.systems.inventory`](#value-inventory) | value |  | The inventory systems, in order: og.containers and og.pickups (list each kind) and og.inventory (places each container's missing slots, then each og.Pickup into the og.Collector inside its sensor). |
| [`og.systems.abilities`](#value-abilities) | value |  | The ability systems, in order: og.abilityList, og.statList, og.statusList, og.modifierList, then og.abilities (charges, locks and presses, then statuses merged and counted down, then stats' values). |

## Values

Provided by the TypeScript runtime: no binding symbol.

<a id="value-cameras"></a>

### `og.systems.cameras`

The camera controllers, in order: og.orbitCamera, og.followCamera, og.follow2D and og.framingCamera, one per component of the name. Each moves og.Camera only while an entity carries its component. List them before the game's systems that read og.Camera: `systems: [...og.systems.cameras, ...yours]`.

```ts
const cameras: readonly System[]
```

```rust
/// The camera controllers, in order: og.orbitCamera, og.followCamera, og.follow2D and og.framingCamera, one per component of the name. Each moves og.Camera only while an entity carries its component. List them before the game's systems that read og.Camera: `systems: [...og.systems.cameras, ...yours]`.
#[og::value]
pub const cameras: List<System> = value;
```

<sub>Module `systems` line 4</sub>

<a id="value-combat"></a>

### `og.systems.combat`

The combat systems, in order: og.combatIndex (lists every og.Attack) and og.combat (last tick's hits as damage, then each og.Attack's move, links and hit volumes). They do nothing until an entity carries og.Attack or og.Health. Usage: `systems: [...og.systems.combat, ...yours]`.

```ts
const combat: readonly System[]
```

```rust
/// The combat systems, in order: og.combatIndex (lists every og.Attack) and og.combat (last tick's hits as damage, then each og.Attack's move, links and hit volumes). They do nothing until an entity carries og.Attack or og.Health. Usage: `systems: [...og.systems.combat, ...yours]`.
#[og::value]
pub const combat: List<System> = value;
```

<sub>Module `systems` line 8</sub>

<a id="value-interact"></a>

### `og.systems.interact`

The interaction systems, in order: og.interactors, og.toggles and og.doors (list each kind) and og.interact (each interactor's focus, hold and use, then plates, then doors and their links). Idle without those records. Usage: `systems: [...og.systems.interact, ...yours]`.

```ts
const interact: readonly System[]
```

```rust
/// The interaction systems, in order: og.interactors, og.toggles and og.doors (list each kind) and og.interact (each interactor's focus, hold and use, then plates, then doors and their links). Idle without those records. Usage: `systems: [...og.systems.interact, ...yours]`.
#[og::value]
pub const interact: List<System> = value;
```

<sub>Module `systems` line 12</sub>

<a id="value-inventory"></a>

### `og.systems.inventory`

The inventory systems, in order: og.containers and og.pickups (list each kind) and og.inventory (places each container's missing slots, then each og.Pickup into the og.Collector inside its sensor). Idle without those records. Usage: `systems: [...og.systems.inventory, ...yours]`.

```ts
const inventory: readonly System[]
```

```rust
/// The inventory systems, in order: og.containers and og.pickups (list each kind) and og.inventory (places each container's missing slots, then each og.Pickup into the og.Collector inside its sensor). Idle without those records. Usage: `systems: [...og.systems.inventory, ...yours]`.
#[og::value]
pub const inventory: List<System> = value;
```

<sub>Module `systems` line 16</sub>

<a id="value-abilities"></a>

### `og.systems.abilities`

The ability systems, in order: og.abilityList, og.statList, og.statusList, og.modifierList, then og.abilities (charges, locks and presses, then statuses merged and counted down, then stats' values). Idle without those records. Usage: `systems: [...og.systems.abilities, ...yours]`.

```ts
const abilities: readonly System[]
```

```rust
/// The ability systems, in order: og.abilityList, og.statList, og.statusList, og.modifierList, then og.abilities (charges, locks and presses, then statuses merged and counted down, then stats' values). Idle without those records. Usage: `systems: [...og.systems.abilities, ...yours]`.
#[og::value]
pub const abilities: List<System> = value;
```

<sub>Module `systems` line 20</sub>
