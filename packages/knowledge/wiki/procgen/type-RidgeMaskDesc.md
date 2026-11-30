<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`procgen`](../procgen.md) · [index](../index.md)

<a id="type-RidgeMaskDesc"></a>

### `RidgeMaskDesc` (desc struct)

The ridge mask's blend.

A desc: every field may be omitted and takes its default; `{}` is valid.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `strength` | `number` | `1` | 0 … 1 | — | — | How much of the noise is ridged (0: none, 1: all). |

```rust
/// The ridge mask's blend.
#[og::desc]
pub struct RidgeMaskDesc {
    /// How much of the noise is ridged (0: none, 1: all).
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(1)]
    pub strength: f32,
}
```

<sub>Module `procgen` line 926</sub>
