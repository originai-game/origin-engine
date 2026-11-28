<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`render`](../render.md) · [index](../index.md)

<a id="fn-capsuleGeometry"></a>

### `og.render.capsuleGeometry`

Make a capsule geometry for og.Mesh (its body's Collider is a capsule of the same radius and half the height).

```ts
og.render.capsuleGeometry(world: World, desc?: CapsuleGeometryDesc): Result<Geometry>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world whose renderer owns the geometry. |
| `desc` | `CapsuleGeometryDesc` | yes | Its radius, length and tessellation. |

**Returns** `Result<Geometry>`.

Binding symbol `og_render_capsule_geometry` · publish builds: kept

```rust
/// Make a capsule geometry for og.Mesh (its body's Collider is a capsule of the same radius and half the height).
pub fn capsuleGeometry(
    /// The world whose renderer owns the geometry.
    world: World,
    /// Its radius, length and tessellation.
    desc: CapsuleGeometryDesc,
) -> Result<Geometry> {
}
```

<sub>Module `render` line 4013</sub>
