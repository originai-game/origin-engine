<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`physics`](../physics.md) · [index](../index.md)

<a id="fn-overlap"></a>

### `og.physics.overlap`

Every collider overlapping a shape, sorted by entity id; the same view of the colliders as castRay.

Also known as: overlap sphere, area query, shapes in range, Unity Physics.OverlapSphere, Godot intersect_shape

```ts
og.physics.overlap(world: World, desc?: OverlapDesc): Result<readonly Entity[]>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world. |
| `desc` | `OverlapDesc` | yes | The shape, its placement and the filter. |

**Returns** `Result<readonly Entity[]>`.

Binding symbol `og_physics_overlap` · publish builds: kept

```rust
/// Every collider overlapping a shape, sorted by entity id; the same view of the colliders as castRay.
#[og::aliases(
    "overlap sphere, area query, shapes in range, Unity Physics.OverlapSphere, Godot intersect_shape"
)]
pub fn overlap(
    /// The world.
    world: World,
    /// The shape, its placement and the filter.
    desc: OverlapDesc,
) -> Result<List<Entity>> {
}
```

<sub>Module `physics` line 2660</sub>
