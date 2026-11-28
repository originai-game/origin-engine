<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`load`](../load.md) · [index](../index.md)

<a id="type-EnvironmentDataDesc"></a>

### `EnvironmentDataDesc` (desc struct)

How og.load.environmentData reads an HDR environment.

A desc: every field may be omitted and takes its default; `{}` is valid.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `size` | `number` | `128` | — | — | — | The prefiltered cube's face size at its sharpest level: a power of two from 16 to 2048 (and at most LoadBudget.textureSize), as a cooked environment's `size`. |
| `intensity` | `number` | `1` | ≥ 0 | — | — | Multiplies the image, as a cooked environment's `intensity`. |
| `budget` | `LoadBudget` | `{}` | — | — | — | The limits it is held to: bytes, and textureSize for the image's width and height. |

```rust
/// How og.load.environmentData reads an HDR environment.
#[og::desc]
pub struct EnvironmentDataDesc {
    /// The prefiltered cube's face size at its sharpest level: a power of two from 16 to 2048 (and at most LoadBudget.textureSize), as a cooked environment's `size`.
    #[og::default(128)]
    pub size: u32,
    /// Multiplies the image, as a cooked environment's `intensity`.
    #[og::default(1)]
    #[og::min(0)]
    pub intensity: f32,
    /// The limits it is held to: bytes, and textureSize for the image's width and height.
    pub budget: LoadBudget,
}
```

<sub>Module `load` line 831</sub>
