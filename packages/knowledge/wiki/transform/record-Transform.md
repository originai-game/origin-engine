<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`transform`](../transform.md) · [index](../index.md)

<a id="record-Transform"></a>

### `og.Transform` (component)

Where an entity is, relative to its parent (or the world).

Token `og.Transform`, registered under the schema name `og.Transform`; its value type is `Transform`.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `position` | `Vector3` | `{ x: 0, y: 0, z: 0 }` | — | `m` | worldspace `root` | The position, as three.js Object3D.position. |
| `quaternion` | `Quaternion` | `{ x: 0, y: 0, z: 0, w: 1 }` | — | — | — | The rotation, as three.js Object3D.quaternion. |
| `scale` | `Vector3` | `{ x: 1, y: 1, z: 1 }` | — | — | — | The scale, as three.js Object3D.scale. |

```rust
/// Where an entity is, relative to its parent (or the world).
#[og::component]
pub struct Transform {
    /// The position, as three.js Object3D.position.
    #[og::unit(m)]
    #[og::worldspace(root)]
    pub position: Vector3,
    /// The rotation, as three.js Object3D.quaternion.
    pub quaternion: Quaternion,
    /// The scale, as three.js Object3D.scale.
    #[og::default(1, 1, 1)]
    pub scale: Vector3,
}
```

<sub>Module `transform` line 7</sub>
