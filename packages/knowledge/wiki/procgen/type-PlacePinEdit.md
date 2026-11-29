<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`procgen`](../procgen.md) · [index](../index.md)

<a id="type-PlacePinEdit"></a>

### `PlacePinEdit` (desc struct)

Adds copies placed by hand, after erasing the placed copies inside `area` and within `clear` of a pin.

A desc: every field may be omitted and takes its default; `{}` is valid.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `pins` | `readonly PlacePin[]` | `[]` | — | — | — | The copies. |
| `area` | `EditShape \| null` | `null` | — | — | — | An area whose placed copies it replaces with the pins (a hand-dressed clearing); absent, none. |
| `clear` | `number` | `0` | ≥ 0 | `m` | — | Metres around each pin kept clear of placed copies. |
| `kinds` | `readonly number[]` | `[]` | — | — | — | The kinds it erases; empty, every kind. |

```rust
/// Adds copies placed by hand, after erasing the placed copies inside `area` and within `clear` of a pin.
#[og::desc]
pub struct PlacePinEdit {
    /// The copies.
    pub pins: List<PlacePin>,
    /// An area whose placed copies it replaces with the pins (a hand-dressed clearing); absent, none.
    pub area: Option<EditShape>,
    /// Metres around each pin kept clear of placed copies.
    #[og::min(0)]
    #[og::unit(m)]
    pub clear: f32,
    /// The kinds it erases; empty, every kind.
    pub kinds: List<u32>,
}
```

<sub>Module `procgen` line 362</sub>
