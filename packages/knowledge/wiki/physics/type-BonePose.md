<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`physics`](../physics.md) · [index](../index.md)

<a id="type-BonePose"></a>

### `BonePose` (struct)

A ragdoll bone's pose as the last step left it (blended with the animation by og.Ragdoll.weight).

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `position` | `Vector3` | `{ x: 0, y: 0, z: 0 }` | — | `m` | — | The bone's position in world space. |
| `quaternion` | `Quaternion` | `{ x: 0, y: 0, z: 0, w: 1 }` | — | — | — | Its rotation in world space. |

```rust
/// A ragdoll bone's pose as the last step left it (blended with the animation by og.Ragdoll.weight).
pub struct BonePose {
    /// The bone's position in world space.
    #[og::unit(m)]
    pub position: Vector3,
    /// Its rotation in world space.
    pub quaternion: Quaternion,
}
```

<sub>Module `physics` line 2888</sub>
