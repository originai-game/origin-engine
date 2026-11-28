<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`input`](../input.md) · [index](../index.md)

<a id="type-BindingConflict"></a>

### `BindingConflict` (struct)

Another binding a rebinding would share a control with: an action of the same action map (or another slot of the same action).

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `action` | `string` | `""` | — | — | — | The other action. |
| `slot` | `number` | `0` | — | — | — | Its binding's slot. |
| `control` | `string` | `""` | — | — | — | The shared control, as the new binding names it. |
| `actionMap` | `string` | `""` | — | — | — | The action map they share. |

```rust
/// Another binding a rebinding would share a control with: an action of the same action map (or another slot of the same action).
pub struct BindingConflict {
    /// The other action.
    pub action: String,
    /// Its binding's slot.
    pub slot: u32,
    /// The shared control, as the new binding names it.
    pub control: String,
    /// The action map they share.
    pub actionMap: String,
}
```

<sub>Module `input` line 197</sub>
