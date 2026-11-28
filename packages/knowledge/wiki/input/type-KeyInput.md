<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`input`](../input.md) · [index](../index.md)

<a id="type-KeyInput"></a>

### `KeyInput` (struct)

A key event. `key` names the physical key as KeyboardEvent.code does: ArrowRight, Space, KeyA.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `key` | `string` | `""` | — | — | — | The physical key code. |
| `action` | `KeyAction` | `"press"` | — | — | — | Press, down or up. |
| `modifiers` | `Modifiers` | `{ alt: false, control: false, platform: false, shift: false }` | — | — | optional | Held modifiers; omitted means none. |
| `at` | `number` | `0` | -1 … 1 | — | optional | When it happened, in ticks from the start of the tick that reads it (-1 to 1; omitted is 0): the KeyDown, KeyUp, PointerDown or PointerUp it raises carry it. |

```rust
/// A key event. `key` names the physical key as KeyboardEvent.code does: ArrowRight, Space, KeyA.
pub struct KeyInput {
    /// The physical key code.
    pub key: String,
    /// Press, down or up.
    pub action: KeyAction,
    /// Held modifiers; omitted means none.
    #[og::optional]
    pub modifiers: Modifiers,
    /// When it happened, in ticks from the start of the tick that reads it (-1 to 1; omitted is 0): the KeyDown, KeyUp, PointerDown or PointerUp it raises carry it.
    #[og::min(-1)]
    #[og::max(1)]
    #[og::optional]
    pub at: f32,
}
```

<sub>Module `input` line 846</sub>
