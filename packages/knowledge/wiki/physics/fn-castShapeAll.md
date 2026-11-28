<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`physics`](../physics.md) · [index](../index.md)

<a id="fn-castShapeAll"></a>

### `og.physics.castShapeAll`

Every collider a shape meets when swept along a direction, nearest first (ties in entity order), at most `maxHits`; the same view of the colliders as castRay.

```ts
og.physics.castShapeAll(world: World, desc?: ShapeCastAllDesc): Result<readonly ShapeCastHit[]>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world. |
| `desc` | `ShapeCastAllDesc` | yes | The shape, its sweep, the filter and the cap. |

**Returns** `Result<readonly ShapeCastHit[]>`: The hits, nearest first; refused for a zero direction or an unknown mesh.

Binding symbol `og_physics_cast_shape_all` · publish builds: kept

```rust
/// Every collider a shape meets when swept along a direction, nearest first (ties in entity order), at most `maxHits`; the same view of the colliders as castRay.
#[og::returns("The hits, nearest first; refused for a zero direction or an unknown mesh.")]
pub fn castShapeAll(
    /// The world.
    world: World,
    /// The shape, its sweep, the filter and the cap.
    desc: ShapeCastAllDesc,
) -> Result<List<ShapeCastHit>> {
}
```

<sub>Module `physics` line 2645</sub>
