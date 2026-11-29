<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`procgen`](../procgen.md) · [index](../index.md)

<a id="type-ClampDesc"></a>

### `ClampDesc` (desc struct)

Limits every height to a range.

A desc: every field may be omitted and takes its default; `{}` is valid.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `minHeight` | `number` | `0` | — | `m` | — | The lowest height kept. |
| `maxHeight` | `number` | `0` | — | `m` | — | The highest height kept. |

```rust
/// Limits every height to a range.
#[og::desc]
pub struct ClampDesc {
    /// The lowest height kept.
    #[og::unit(m)]
    pub minHeight: f32,
    /// The highest height kept.
    #[og::unit(m)]
    pub maxHeight: f32,
}
```

<sub>Module `procgen` line 1240</sub>
