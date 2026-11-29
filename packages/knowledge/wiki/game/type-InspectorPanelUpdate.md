<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`game`](../game.md) · [index](../index.md)

<a id="type-InspectorPanelUpdate"></a>

### `InspectorPanelUpdate` (struct)

A retained inspector update; values are reflected component and resource data.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `changed` | `boolean` | `false` | — | — | — | Values changed since the last take. |
| `values` | `WireValue` | `null` | — | — | — | Panel values, or null when closed. |

```rust
/// A retained inspector update; values are reflected component and resource data.
pub struct InspectorPanelUpdate {
    /// Values changed since the last take.
    pub changed: bool,
    /// Panel values, or null when closed.
    pub values: WireValue,
}
```

<sub>Module `game` line 251</sub>
