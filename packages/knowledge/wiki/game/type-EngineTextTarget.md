<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`game`](../game.md) · [index](../index.md)

<a id="type-EngineTextTarget"></a>

### `EngineTextTarget` (struct)

The focused text control's host overlay, in surface CSS pixels.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `path` | `string` | `""` | — | — | — | Retained UI node path. |
| `rect` | `[number, number, number, number]` | `[0, 0, 0, 0]` | — | — | — | Control x, y, width and height. |
| `caret` | `[number, number, number, number]` | `[0, 0, 0, 0]` | — | — | — | Caret x, y, width and height. |
| `multiline` | `boolean` | `false` | — | — | — | The control accepts multiple lines. |
| `selection` | `string` | `""` | — | — | — | Selected text; empty when nothing is selected. |
| `composing` | `boolean` | `false` | — | — | — | An input method is composing. |
| `type` | `string` | `""` | — | — | optional | HTML input type; absent uses text. |
| `inputmode` | `string` | `""` | — | — | optional | Virtual keyboard hint. |
| `autocomplete` | `string` | `""` | — | — | optional | Autofill hint. |
| `secret` | `boolean` | `false` | — | — | optional | Password control; absent means false. |

```rust
/// The focused text control's host overlay, in surface CSS pixels.
pub struct EngineTextTarget {
    /// Retained UI node path.
    pub path: String,
    /// Control x, y, width and height.
    pub rect: Array<f64, 4>,
    /// Caret x, y, width and height.
    pub caret: Array<f64, 4>,
    /// The control accepts multiple lines.
    pub multiline: bool,
    /// Selected text; empty when nothing is selected.
    pub selection: String,
    /// An input method is composing.
    pub composing: bool,
    /// HTML input type; absent uses text.
    #[og::optional]
    pub r#type: String,
    /// Virtual keyboard hint.
    #[og::optional]
    pub inputmode: String,
    /// Autofill hint.
    #[og::optional]
    pub autocomplete: String,
    /// Password control; absent means false.
    #[og::optional]
    pub secret: bool,
}
```

<sub>Module `game` line 129</sub>
