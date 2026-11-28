<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`input`](../input.md) · [index](../index.md)

<a id="type-TextEntry"></a>

### `TextEntry` (struct)

Typed or composed text: what the page's `beforeinput` inserted (a key's character, a paste, an input method's commit), or with `composing` an input method's composition so far. Raises TextInput events; the UI's focused text field takes them.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `text` | `string` | `""` | — | — | — | The text. |
| `composing` | `boolean` | `false` | — | — | optional | An input method's composition, not yet committed: it replaces the composition before it, and empty ends it. Omitted is false: committed text. |

```rust
/// Typed or composed text: what the page's `beforeinput` inserted (a key's character, a paste, an input method's commit), or with `composing` an input method's composition so far. Raises TextInput events; the UI's focused text field takes them.
pub struct TextEntry {
    /// The text.
    pub text: String,
    /// An input method's composition, not yet committed: it replaces the composition before it, and empty ends it. Omitted is false: committed text.
    #[og::optional]
    pub composing: bool,
}
```

<sub>Module `input` line 958</sub>
