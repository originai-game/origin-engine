<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`procgen`](../procgen.md) · [index](../index.md)

<a id="type-EditRaiseDesc"></a>

### `EditRaiseDesc` (desc struct)

Raises the ground inside an area (lowers it with a negative amount), easing to nothing over `falloff` beyond its outline.

A desc: every field may be omitted and takes its default; `{}` is valid.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `area` | `EditShape` | `{}` | — | — | — | Where. |
| `falloff` | `number` | `0` | ≥ 0 | `m` | — | Metres beyond the outline over which it eases out (0: a hard edge). |
| `amount` | `number` | `1` | — | `m` | — | How far the ground moves up; negative moves it down. |

```rust
/// Raises the ground inside an area (lowers it with a negative amount), easing to nothing over `falloff` beyond its outline.
#[og::desc]
pub struct EditRaiseDesc {
    /// Where.
    pub area: EditShape,
    /// Metres beyond the outline over which it eases out (0: a hard edge).
    #[og::min(0)]
    #[og::unit(m)]
    pub falloff: f32,
    /// How far the ground moves up; negative moves it down.
    #[og::default(1)]
    #[og::unit(m)]
    pub amount: f32,
}
```

<sub>Module `procgen` line 1539</sub>
