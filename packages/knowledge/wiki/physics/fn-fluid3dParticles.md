<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`physics`](../physics.md) · [index](../index.md)

<a id="fn-fluid3dParticles"></a>

### `og.physics.fluid3dParticles`

An og.Fluid3D's particle positions after the last step, in world space (emitted particles last, in the order they appeared).

```ts
og.physics.fluid3dParticles(world: World, entity: Entity): Result<readonly Vector3[]>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world. |
| `entity` | `Entity` | no | The fluid's entity. |

**Returns** `Result<readonly Vector3[]>`: Refused for an entity without an og.Fluid3D.

Binding symbol `og_physics_fluid3d_particles` · publish builds: kept

```rust
/// An og.Fluid3D's particle positions after the last step, in world space (emitted particles last, in the order they appeared).
#[og::returns("Refused for an entity without an og.Fluid3D.")]
pub fn fluid3dParticles(
    /// The world.
    world: World,
    /// The fluid's entity.
    entity: Entity,
) -> Result<List<Vector3>> {
}
```

<sub>Module `physics` line 2962</sub>
