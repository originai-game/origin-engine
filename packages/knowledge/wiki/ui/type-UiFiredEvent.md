<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`ui`](../ui.md) · [index](../index.md)

<a id="type-UiFiredEvent"></a>

### `UiFiredEvent` (struct)

A UI input event, dispatched by node identity.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `id` | `number` | `0` | — | — | — | Renderer node ID. |
| `event` | `UiEventKind` | `"press"` | — | — | — | Event kind. |
| `x` | `number` | `0` | — | — | — | Surface pointer x in CSS px. |
| `y` | `number` | `0` | — | — | — | Surface pointer y in CSS px. |
| `key` | `string` | `""` | — | — | — | Event key or action name. |
| `value` | `string` | `""` | — | — | — | Event value. |
| `bounds` | `UiRect \| null` | `null` | — | — | — | Parent-relative border box before transforms for layout events; null otherwise. |

```rust
/// A UI input event, dispatched by node identity.
pub struct UiFiredEvent {
    /// Renderer node ID.
    pub id: u32,
    /// Event kind.
    pub event: UiEventKind,
    /// Surface pointer x in CSS px.
    pub x: f32,
    /// Surface pointer y in CSS px.
    pub y: f32,
    /// Event key or action name.
    pub key: String,
    /// Event value.
    pub value: String,
    /// Parent-relative border box before transforms for layout events; null otherwise.
    pub bounds: Option<UiRect>,
}
```

<sub>Module `ui` line 1091</sub>
