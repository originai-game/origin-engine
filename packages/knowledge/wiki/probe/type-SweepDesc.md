<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`probe`](../probe.md) · [index](../index.md)

<a id="type-SweepDesc"></a>

### `SweepDesc` (desc struct)

A parameter sweep: for each value, restore the snapshot taken at the call, patch, advance and capture.

A desc: every field may be omitted and takes its default; `{}` is valid.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `id` | `string` | `""` | — | — | — | The probe id of the entity. |
| `parameter` | `string` | `""` | — | — | — | The parameter, as `Health.hp`. |
| `values` | `readonly WireValue[]` | `[]` | — | — | — | The values to try, in order. |
| `steps` | `number` | `0` | — | — | — | Fixed steps to advance after each patch. |
| `width` | `number` | `0` | — | — | — | Capture width; 0 is the render target's. |
| `height` | `number` | `0` | — | — | — | Capture height; 0 is the render target's. |

```rust
/// A parameter sweep: for each value, restore the snapshot taken at the call, patch, advance and capture.
#[og::desc]
pub struct SweepDesc {
    /// The probe id of the entity.
    pub id: String,
    /// The parameter, as `Health.hp`.
    pub parameter: String,
    /// The values to try, in order.
    pub values: List<WireValue>,
    /// Fixed steps to advance after each patch.
    pub steps: u32,
    /// Capture width; 0 is the render target's.
    pub width: u32,
    /// Capture height; 0 is the render target's.
    pub height: u32,
}
```

<sub>Module `probe` line 658</sub>
