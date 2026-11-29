<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`procgen`](../procgen.md) · [index](../index.md)

<a id="type-PlantBoundsDesc"></a>

### `PlantBoundsDesc` (desc struct)

Optional centreline growth box in local metres, min < max on every axis.

A desc: every field may be omitted and takes its default; `{}` is valid.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `min` | `Vector3` | `{ x: 0, y: 0, z: 0 }` | — | — | — | Inclusive minimum corner. |
| `max` | `Vector3` | `{ x: 0, y: 0, z: 0 }` | — | — | — | Inclusive maximum corner. |

```rust
/// Optional centreline growth box in local metres, min < max on every axis.
#[og::desc]
pub struct PlantBoundsDesc {
    /// Inclusive minimum corner.
    pub min: Vector3,
    /// Inclusive maximum corner.
    pub max: Vector3,
}
```

<sub>Module `procgen` line 1195</sub>
