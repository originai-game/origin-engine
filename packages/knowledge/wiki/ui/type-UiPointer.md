<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`ui`](../ui.md) · [index](../index.md)

<a id="type-UiPointer"></a>

### `UiPointer` (struct)

The primary pointer as the UI reads it this tick.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `x` | `number` | `0` | — | `cssPx` | — | Its x from the surface's left. |
| `y` | `number` | `0` | — | `cssPx` | — | Its y from the surface's top. |
| `inside` | `boolean` | `false` | — | — | — | It is over the surface: false for a mouse that left it, or a touch screen with no finger down. |
| `down` | `boolean` | `false` | — | — | — | Its button or finger is down. |
| `justPressed` | `boolean` | `false` | — | — | — | Its button or finger went down this tick: where a drag a component runs itself (an inventory's item, a card) starts. |
| `justReleased` | `boolean` | `false` | — | — | — | Its button or finger came up this tick: where such a drag ends. |
| `shift` | `boolean` | `false` | — | — | — | A Shift key is held (a split stack, a quick transfer, a range of a list). |
| `ctrl` | `boolean` | `false` | — | — | — | A Control key is held. |
| `alt` | `boolean` | `false` | — | — | — | An Alt (Option) key is held. |

```rust
/// The primary pointer as the UI reads it this tick.
pub struct UiPointer {
    /// Its x from the surface's left.
    #[og::unit(cssPx)]
    pub x: f32,
    /// Its y from the surface's top.
    #[og::unit(cssPx)]
    pub y: f32,
    /// It is over the surface: false for a mouse that left it, or a touch screen with no finger down.
    pub inside: bool,
    /// Its button or finger is down.
    pub down: bool,
    /// Its button or finger went down this tick: where a drag a component runs itself (an inventory's item, a card) starts.
    pub justPressed: bool,
    /// Its button or finger came up this tick: where such a drag ends.
    pub justReleased: bool,
    /// A Shift key is held (a split stack, a quick transfer, a range of a list).
    pub shift: bool,
    /// A Control key is held.
    pub ctrl: bool,
    /// An Alt (Option) key is held.
    pub alt: bool,
}
```

<sub>Module `ui` line 350</sub>
