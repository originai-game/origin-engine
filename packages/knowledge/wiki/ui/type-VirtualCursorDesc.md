<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`ui`](../ui.md) · [index](../index.md)

<a id="type-VirtualCursorDesc"></a>

### `VirtualCursorDesc` (desc struct)

A pad's virtual cursor (docs/ui.md §2.1). The zero value moves at 900 units a second, takes a quarter second from a fine start to full speed, has a half-strength magnet and scrolls 1200 units a second.

A desc: every field may be omitted and takes its default; `{}` is valid.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `speed` | `number` | `0` | ≥ 0 | `cssPx` | — | Units a second at full tilt; 0 is 900. |
| `accelMs` | `number` | `0` | — | `ms` | — | How long a held stick takes from a third of its speed to all of it, for fine aim first; 0 is 250, negative is none. |
| `magnet` | `number` | `0` | ≤ 1 | — | — | 0 to 1: how much it slows over a control and, once the stick rests, pulls to the control's centre; 0 takes the style's motion magnet (the design language's timing table: 0.5), negative is none. |
| `scroll` | `number` | `0` | — | `cssPx` | — | Units a second the right stick scrolls under it at full tilt; 0 is 1200, negative leaves the right stick to the game. |

```rust
/// A pad's virtual cursor (docs/ui.md §2.1). The zero value moves at 900 units a second, takes a quarter second from a fine start to full speed, has a half-strength magnet and scrolls 1200 units a second.
#[og::desc]
pub struct VirtualCursorDesc {
    /// Units a second at full tilt; 0 is 900.
    #[og::min(0)]
    #[og::unit(cssPx)]
    pub speed: f32,
    /// How long a held stick takes from a third of its speed to all of it, for fine aim first; 0 is 250, negative is none.
    #[og::unit(ms)]
    pub accelMs: f32,
    /// 0 to 1: how much it slows over a control and, once the stick rests, pulls to the control's centre; 0 takes the style's motion magnet (the design language's timing table: 0.5), negative is none.
    #[og::max(1)]
    pub magnet: f32,
    /// Units a second the right stick scrolls under it at full tilt; 0 is 1200, negative leaves the right stick to the game.
    #[og::unit(cssPx)]
    pub scroll: f32,
}
```

<sub>Module `ui` line 399</sub>
