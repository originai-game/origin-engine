<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`procgen`](../procgen.md) · [index](../index.md)

<a id="type-PlacePin"></a>

### `PlacePin` (desc struct)

A copy placed by hand: it stands at x and z on the ground, keeps its turn and scale, and holds when the seed or the layers change.

A desc: every field may be omitted and takes its default; `{}` is valid.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `position` | `Vector3` | `{ x: 0, y: 0, z: 0 }` | — | `m` | — | World x and z; y is metres above the ground there (0 stands on it). |
| `quaternion` | `Quaternion` | `{ x: 0, y: 0, z: 0, w: 1 }` | — | — | — | Its rotation, as is (not leant with the ground). |
| `scale` | `number` | `1` | ≥ 0 | — | — | Its uniform scale. |
| `kind` | `number` | `0` | ≤ 65535 | — | — | Its kind, 0 to 65535. |
| `tags` | `number` | `0` | — | — | — | Its bits. |

```rust
/// A copy placed by hand: it stands at x and z on the ground, keeps its turn and scale, and holds when the seed or the layers change.
#[og::desc]
pub struct PlacePin {
    /// World x and z; y is metres above the ground there (0 stands on it).
    #[og::unit(m)]
    pub position: Vector3,
    /// Its rotation, as is (not leant with the ground).
    pub quaternion: Quaternion,
    /// Its uniform scale.
    #[og::default(1)]
    #[og::min(0)]
    pub scale: f32,
    /// Its kind, 0 to 65535.
    #[og::max(65535)]
    pub kind: u32,
    /// Its bits.
    pub tags: u32,
}
```

<sub>Module `procgen` line 355</sub>
