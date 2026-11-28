<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`input`](../input.md) · [index](../index.md)

<a id="type-DeadzoneDesc"></a>

### `DeadzoneDesc` (desc struct)

A pad's dead zones: what its sticks and triggers read as rest. The player's to set (a settings slider); og.input.saveBindings keeps them.

A desc: every field may be omitted and takes its default; `{}` is valid.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `pad` | `number` | `-1` | -1 … 7 | — | — | The pad, 0 to 7; -1 every pad. |
| `stick` | `number` | `0.15` | 0 … 0.95 | — | — | The sticks' (radial for a stick's two axes). |
| `trigger` | `number` | `0.05` | 0 … 0.95 | — | — | The triggers'. |

```rust
/// A pad's dead zones: what its sticks and triggers read as rest. The player's to set (a settings slider); og.input.saveBindings keeps them.
#[og::desc]
pub struct DeadzoneDesc {
    /// The pad, 0 to 7; -1 every pad.
    #[og::default(-1)]
    #[og::min(-1)]
    #[og::max(7)]
    pub pad: i32,
    /// The sticks' (radial for a stick's two axes).
    #[og::default(0.15)]
    #[og::min(0)]
    #[og::max(0.95)]
    pub stick: f32,
    /// The triggers'.
    #[og::default(0.05)]
    #[og::min(0)]
    #[og::max(0.95)]
    pub trigger: f32,
}
```

<sub>Module `input` line 352</sub>
