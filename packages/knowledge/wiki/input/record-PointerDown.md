<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`input`](../input.md) · [index](../index.md)

<a id="record-PointerDown"></a>

### `og.PointerDown` (event)

A pointer button went down (or a touch landed).

Token `og.PointerDown`, registered under the schema name `og.PointerDown`; its value type is `PointerDown`.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `x` | `number` | `0` | — | `cssPx` | — | Horizontal position in CSS pixels. |
| `y` | `number` | `0` | — | `cssPx` | — | Vertical position in CSS pixels. |
| `button` | `PointerButton` | `"none"` | — | — | — | The button. |
| `id` | `number` | `0` | — | — | — | Which pointer: 0 the primary one, 1 to 4 further touches (og.Pointers). |
| `at` | `number` | `0` | -1 … 1 | — | — | When it happened, in ticks from the start of the tick that reads it, -1 to 1 (0 when the host gave no time): its world time is `time.elapsed + at * time.dt`. Part of the event, so a replay carries it. |

```rust
/// A pointer button went down (or a touch landed).
#[og::event]
pub struct PointerDown {
    /// Horizontal position in CSS pixels.
    #[og::unit(cssPx)]
    pub x: f32,
    /// Vertical position in CSS pixels.
    #[og::unit(cssPx)]
    pub y: f32,
    /// The button.
    pub button: PointerButton,
    /// Which pointer: 0 the primary one, 1 to 4 further touches (og.Pointers).
    pub id: u32,
    /// When it happened, in ticks from the start of the tick that reads it, -1 to 1 (0 when the host gave no time): its world time is `time.elapsed + at * time.dt`. Part of the event, so a replay carries it.
    #[og::min(-1)]
    #[og::max(1)]
    pub at: f32,
}
```

<sub>Module `input` line 1545</sub>
