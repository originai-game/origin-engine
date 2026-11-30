<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`ui`](../ui.md) · [index](../index.md)

<a id="type-UiListenOp"></a>

### `UiListenOp` (struct)

An event subscription.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `id` | `number` | `0` | — | — | — | Renderer node ID. |
| `event` | `UiEventKind` | `"press"` | — | — | — | Event to observe. |
| `on` | `boolean` | `false` | — | — | — | Subscribe or unsubscribe. |

```rust
/// An event subscription.
pub struct UiListenOp {
    /// Renderer node ID.
    pub id: u32,
    /// Event to observe.
    pub event: UiEventKind,
    /// Subscribe or unsubscribe.
    pub on: bool,
}
```

<sub>Module `ui` line 1013</sub>
