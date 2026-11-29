<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`physics`](../physics.md) · [index](../index.md)

<a id="fn-garmentPoints"></a>

### `og.physics.garmentPoints`

An og.Garment's points after the last step, in the world: one per position of the garment's mesh (vertices at the same position, split along a seam, share one), in the order the mesh first uses them.

```ts
og.physics.garmentPoints(world: World, entity: Entity): Result<readonly Vector3[]>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world. |
| `entity` | `Entity` | no | The garment's entity. |

**Returns** `Result<readonly Vector3[]>`: Refused for an entity without an og.Garment, or one not simulated yet (it needs og.Model, og.Skeleton and a loaded og.load.animation of the model).

Binding symbol `og_physics_garment_points` · publish builds: kept

```rust
/// An og.Garment's points after the last step, in the world: one per position of the garment's mesh (vertices at the same position, split along a seam, share one), in the order the mesh first uses them.
#[og::returns(
    "Refused for an entity without an og.Garment, or one not simulated yet (it needs og.Model, og.Skeleton and a loaded og.load.animation of the model)."
)]
pub fn garmentPoints(
    /// The world.
    world: World,
    /// The garment's entity.
    entity: Entity,
) -> Result<List<Vector3>> {
}
```

<sub>Module `physics` line 2920</sub>
