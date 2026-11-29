<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`physics`](../physics.md) · [index](../index.md)

<a id="fn-massProperties"></a>

### `og.physics.massProperties`

The live simulation's computed mass, world centre of mass and local principal inertia for a RigidBody entity, or null if not a body. Uses the same initialization and tick boundary as castRay.

```ts
og.physics.massProperties(world: World, entity: Entity): Result<MassProperties | null>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world. |
| `entity` | `Entity` | no | The body's entity. |

**Returns** `Result<MassProperties | null>`.

Binding symbol `og_physics_mass_properties` · publish builds: kept

```rust
/// The live simulation's computed mass, world centre of mass and local principal inertia for a RigidBody entity, or null if not a body. Uses the same initialization and tick boundary as castRay.
pub fn massProperties(
    /// The world.
    world: World,
    /// The body's entity.
    entity: Entity,
) -> Result<Option<MassProperties>> {
}
```

<sub>Module `physics` line 2689</sub>
