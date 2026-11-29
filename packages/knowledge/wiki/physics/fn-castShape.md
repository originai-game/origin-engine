<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`physics`](../physics.md) · [index](../index.md)

<a id="fn-castShape"></a>

### `og.physics.castShape`

The first collider a shape meets when swept along a direction; the same view of the colliders as castRay.

```ts
og.physics.castShape(world: World, desc?: ShapeCastDesc): Result<ShapeCastHit | null>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world. |
| `desc` | `ShapeCastDesc` | yes | The shape, its sweep and the filter. |

**Returns** `Result<ShapeCastHit | null>`: The hit, or null; refused for a zero direction or an unknown mesh.

Binding symbol `og_physics_cast_shape` · publish builds: kept

```rust
/// The first collider a shape meets when swept along a direction; the same view of the colliders as castRay.
#[og::returns("The hit, or null; refused for a zero direction or an unknown mesh.")]
pub fn castShape(
    /// The world.
    world: World,
    /// The shape, its sweep and the filter.
    desc: ShapeCastDesc,
) -> Result<Option<ShapeCastHit>> {
}
```

<sub>Module `physics` line 2640</sub>
