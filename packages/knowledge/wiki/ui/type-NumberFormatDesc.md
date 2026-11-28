<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`ui`](../ui.md) · [index](../index.md)

<a id="type-NumberFormatDesc"></a>

### `NumberFormatDesc` (desc struct)

How og.ui.formatNumber and the counters write a number.

A desc: every field may be omitted and takes its default; `{}` is valid.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `notation` | `Notation` | `"grouped"` | — | — | — | The notation. |
| `decimals` | `number \| null` | `null` | — | — | — | Fixed digits after the point; null uses whole grouped numbers, CLDR compact precision, or three significant digits for extended notations. |
| `exponent` | `number` | `0` | — | — | — | The value is value × 10^exponent: numbers past 1e308 (an idle game's 1.5e420 is value 1.5, exponent 420). |
| `sign` | `boolean` | `false` | — | — | — | A + before positive values. |
| `prefix` | `string` | `""` | — | — | — | Text before it ($). |
| `suffix` | `string` | `""` | — | — | — | Text after it ( XP, %). |
| `group` | `string \| null` | `null` | — | — | — | Explicit custom thousands separator; null follows the active locale. |
| `point` | `string \| null` | `null` | — | — | — | Explicit custom decimal point; null follows the active locale. |

```rust
/// How og.ui.formatNumber and the counters write a number.
#[og::desc]
pub struct NumberFormatDesc {
    /// The notation.
    pub notation: Notation,
    /// Fixed digits after the point; null uses whole grouped numbers, CLDR compact precision, or three significant digits for extended notations.
    pub decimals: Option<u32>,
    /// The value is value × 10^exponent: numbers past 1e308 (an idle game's 1.5e420 is value 1.5, exponent 420).
    pub exponent: i32,
    /// A + before positive values.
    pub sign: bool,
    /// Text before it ($).
    pub prefix: String,
    /// Text after it ( XP, %).
    pub suffix: String,
    /// Explicit custom thousands separator; null follows the active locale.
    pub group: Option<String>,
    /// Explicit custom decimal point; null follows the active locale.
    pub point: Option<String>,
}
```

<sub>Module `ui` line 559</sub>
