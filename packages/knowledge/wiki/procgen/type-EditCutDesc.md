<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`procgen`](../procgen.md) · [index](../index.md)

<a id="type-EditCutDesc"></a>

### `EditCutDesc` (desc struct)

Cuts or fills the cells whose centre weighs at least a half.

A desc: every field may be omitted and takes its default; `{}` is valid.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `area` | `EditShape` | `{}` | — | — | — | Where. |
| `falloff` | `number` | `0` | ≥ 0 | `m` | — | Metres beyond the outline over which its weight eases out; cells past half of it are untouched. |

```rust
/// Cuts or fills the cells whose centre weighs at least a half.
#[og::desc]
pub struct EditCutDesc {
    /// Where.
    pub area: EditShape,
    /// Metres beyond the outline over which its weight eases out; cells past half of it are untouched.
    #[og::min(0)]
    #[og::unit(m)]
    pub falloff: f32,
}
```

<sub>Module `procgen` line 1715</sub>
