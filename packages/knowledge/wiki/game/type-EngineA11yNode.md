<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`game`](../game.md) · [index](../index.md)

<a id="type-EngineA11yNode"></a>

### `EngineA11yNode` (struct)

One changed accessibility node, including its ordered children.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `path` | `string` | `""` | — | — | — | Retained UI node path; the canvas root is "0". |
| `role` | `string` | `""` | — | — | — | ARIA role. |
| `name` | `string` | `""` | — | — | — | Accessible name. |
| `description` | `string` | `""` | — | — | — | Description or placeholder; empty for none. |
| `value` | `string` | `""` | — | — | — | Textual value. |
| `states` | `readonly string[]` | `[]` | — | — | — | Active ARIA states. |
| `valueMin` | `number \| null` | `null` | — | — | — | Range minimum; null without a range. |
| `valueMax` | `number \| null` | `null` | — | — | — | Range maximum; null without a range. |
| `valueNow` | `number \| null` | `null` | — | — | — | Numeric value; null without a range. |
| `level` | `number \| null` | `null` | — | — | — | Heading level; null for other roles. |
| `live` | `string` | `""` | — | — | — | Live announcement setting: polite, assertive, or empty for none. |
| `atomic` | `boolean` | `false` | — | — | — | Announce the live region's entire text. |
| `x` | `number` | `0` | — | — | — | Left edge in surface CSS pixels. |
| `y` | `number` | `0` | — | — | — | Top edge in surface CSS pixels. |
| `width` | `number` | `0` | — | — | — | Width in surface CSS pixels. |
| `height` | `number` | `0` | — | — | — | Height in surface CSS pixels. |
| `children` | `readonly string[]` | `[]` | — | — | — | Child node paths in tree order. |

```rust
/// One changed accessibility node, including its ordered children.
pub struct EngineA11yNode {
    /// Retained UI node path; the canvas root is "0".
    pub path: String,
    /// ARIA role.
    pub role: String,
    /// Accessible name.
    pub name: String,
    /// Description or placeholder; empty for none.
    pub description: String,
    /// Textual value.
    pub value: String,
    /// Active ARIA states.
    pub states: List<String>,
    /// Range minimum; null without a range.
    pub valueMin: Option<f64>,
    /// Range maximum; null without a range.
    pub valueMax: Option<f64>,
    /// Numeric value; null without a range.
    pub valueNow: Option<f64>,
    /// Heading level; null for other roles.
    pub level: Option<u32>,
    /// Live announcement setting: polite, assertive, or empty for none.
    pub live: String,
    /// Announce the live region's entire text.
    pub atomic: bool,
    /// Left edge in surface CSS pixels.
    pub x: f64,
    /// Top edge in surface CSS pixels.
    pub y: f64,
    /// Width in surface CSS pixels.
    pub width: f64,
    /// Height in surface CSS pixels.
    pub height: f64,
    /// Child node paths in tree order.
    pub children: List<String>,
}
```

<sub>Module `game` line 177</sub>
