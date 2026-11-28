<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`input`](../input.md) · [index](../index.md)

<a id="record-Wheel"></a>

### `og.Wheel` (event)

A wheel or trackpad scroll.

Token `og.Wheel`, registered under the schema name `og.Wheel`; its value type is `Wheel`.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `deltaX` | `number` | `0` | — | — | — | Horizontal scroll in CSS pixels: positive scrolls right. |
| `deltaY` | `number` | `0` | — | — | — | Vertical scroll in CSS pixels, as the browser's deltaY: positive scrolls down (the wheel rolled towards the player). |

```rust
/// A wheel or trackpad scroll.
#[og::event]
pub struct Wheel {
    /// Horizontal scroll in CSS pixels: positive scrolls right.
    pub deltaX: f32,
    /// Vertical scroll in CSS pixels, as the browser's deltaY: positive scrolls down (the wheel rolled towards the player).
    pub deltaY: f32,
}
```

<sub>Module `input` line 1567</sub>
