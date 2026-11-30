<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`game`](../game.md) · [index](../index.md)

<a id="type-InspectorPanelEvent"></a>

### `InspectorPanelEvent` (struct)

An inspector control event. Value follows the reflected control's type.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `kind` | `string` | `""` | — | — | — | Event kind. |
| `name` | `string` | `""` | — | — | — | Control or property name. |
| `row` | `string` | `""` | — | — | — | Shown row key. |
| `value` | `WireValue` | `null` | — | — | — | Reflected control value. |

```rust
/// An inspector control event. Value follows the reflected control's type.
pub struct InspectorPanelEvent {
    /// Event kind.
    pub kind: String,
    /// Control or property name.
    pub name: String,
    /// Shown row key.
    pub row: String,
    /// Reflected control value.
    pub value: WireValue,
}
```

<sub>Module `game` line 241</sub>
