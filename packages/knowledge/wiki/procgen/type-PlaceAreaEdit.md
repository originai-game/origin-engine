<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`procgen`](../procgen.md) · [index](../index.md)

<a id="type-PlaceAreaEdit"></a>

### `PlaceAreaEdit` (desc struct)

Erases placed copies inside (exclude) or outside (include) an area.

A desc: every field may be omitted and takes its default; `{}` is valid.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `area` | `EditShape` | `{}` | — | — | — | The area, in the world frame. |
| `kinds` | `readonly number[]` | `[]` | — | — | — | The kinds it erases; empty, every kind. |

```rust
/// Erases placed copies inside (exclude) or outside (include) an area.
#[og::desc]
pub struct PlaceAreaEdit {
    /// The area, in the world frame.
    pub area: EditShape,
    /// The kinds it erases; empty, every kind.
    pub kinds: List<u32>,
}
```

<sub>Module `procgen` line 353</sub>
