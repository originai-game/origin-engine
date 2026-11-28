<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`destruction`](../destruction.md) · [index](../index.md)

<a id="type-Carve2dDesc"></a>

### `Carve2dDesc` (desc struct)

A round hole for og.destruction.carve2d.

A desc: every field may be omitted and takes its default; `{}` is valid.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `point` | `Vector3` | `{ x: 0, y: 0, z: 0 }` | — | `m` | — | Its centre, in world space (its xy). |
| `radius` | `number` | `1` | ≥ 0 | `m` | — | Its radius: every cell whose centre is within it is emptied (bedrock stays). |

```rust
/// A round hole for og.destruction.carve2d.
#[og::desc]
pub struct Carve2dDesc {
    /// Its centre, in world space (its xy).
    #[og::unit(m)]
    pub point: Vector3,
    /// Its radius: every cell whose centre is within it is emptied (bedrock stays).
    #[og::default(1)]
    #[og::min(0)]
    #[og::unit(m)]
    pub radius: f32,
}
```

<sub>Module `destruction` line 522</sub>
