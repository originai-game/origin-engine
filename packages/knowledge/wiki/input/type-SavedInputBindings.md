<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`input`](../input.md) · [index](../index.md)

<a id="type-SavedInputBindings"></a>

### `SavedInputBindings` (struct)

The player's rebound actions and settings, including actions not defined yet.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `bindings` | `Readonly<Record<string, readonly InputBinding[]>>` | `{}` | — | — | — | Rebound slots by action name. |
| `toggles` | `Readonly<Record<string, boolean>>` | `{}` | — | — | — | Toggle choices by action name. |
| `deadzones` | `readonly DeadzoneDesc[]` | `[]` | — | — | — | Pads with non-default dead zones. |
| `sensitivity` | `Readonly<Record<string, readonly SavedInputSensitivity[]>>` | `{}` | — | — | — | Non-default sensitivity by action name. |

```rust
/// The player's rebound actions and settings, including actions not defined yet.
pub struct SavedInputBindings {
    /// Rebound slots by action name.
    pub bindings: Map<List<InputBinding>>,
    /// Toggle choices by action name.
    pub toggles: Map<bool>,
    /// Pads with non-default dead zones.
    pub deadzones: List<DeadzoneDesc>,
    /// Non-default sensitivity by action name.
    pub sensitivity: Map<List<SavedInputSensitivity>>,
}
```

<sub>Module `input` line 581</sub>
