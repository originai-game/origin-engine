<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`physics`](../physics.md) · [index](../index.md)

<a id="fn-fluidParticles"></a>

### `og.physics.fluidParticles`

An og.Fluid2D's particle positions after the last step, in world space.

```ts
og.physics.fluidParticles(world: World, entity: Entity): Result<readonly Vector2[]>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world. |
| `entity` | `Entity` | no | The fluid's entity. |

**Returns** `Result<readonly Vector2[]>`: Refused for an entity without an og.Fluid2D.

Binding symbol `og_physics_fluid_particles` · publish builds: kept

```rust
/// An og.Fluid2D's particle positions after the last step, in world space.
#[og::returns("Refused for an entity without an og.Fluid2D.")]
pub fn fluidParticles(
    /// The world.
    world: World,
    /// The fluid's entity.
    entity: Entity,
) -> Result<List<Vector2>> {
}
```

<sub>Module `physics` line 2947</sub>
