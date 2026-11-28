<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`story`](../story.md) · [index](../index.md)

<a id="type-ChosenView"></a>

### `ChosenView` (struct)

The choice made while a line was shown.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `index` | `number` | `0` | — | — | — | Its ChoiceView.index. |
| `text` | `string` | `""` | — | — | — | Its text, resolved in the active locale. |
| `spans` | `readonly TextSpan[]` | `[]` | — | — | — | Localized Yarn attributes in Unicode scalar offsets. |

```rust
/// The choice made while a line was shown.
pub struct ChosenView {
    /// Its ChoiceView.index.
    pub index: u32,
    /// Its text, resolved in the active locale.
    pub text: String,
    /// Localized Yarn attributes in Unicode scalar offsets.
    pub spans: List<TextSpan>,
}
```

<sub>Module `story` line 258</sub>
