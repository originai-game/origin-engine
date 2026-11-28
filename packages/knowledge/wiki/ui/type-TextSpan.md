<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`ui`](../ui.md) · [index](../index.md)

<a id="type-TextSpan"></a>

### `TextSpan` (struct)

A named attribute range in plain text for presentation stores and rich text. Offsets count Unicode scalar values, not UTF-8 bytes, JavaScript UTF-16 code units or grapheme clusters. Unknown names and properties remain game data. A character span may cover the complete Speaker: prefix, including its separator. Text is never reinterpreted as markup.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `name` | `string` | `""` | — | — | — | The span kind or role name, for example emphasis or character. |
| `position` | `number` | `0` | — | — | — | Start in Unicode scalar values; an astral character counts once. |
| `length` | `number` | `0` | — | — | — | Number of Unicode scalars. Zero is a metadata marker. |
| `properties` | `Readonly<Record<string, string \| number \| boolean>>` | `{}` | — | — | — | Typed attribute properties: only string, finite number or boolean, never nested data or null. |

```rust
/// A named attribute range in plain text for presentation stores and rich text. Offsets count Unicode scalar values, not UTF-8 bytes, JavaScript UTF-16 code units or grapheme clusters. Unknown names and properties remain game data. A character span may cover the complete Speaker: prefix, including its separator. Text is never reinterpreted as markup.
pub struct TextSpan {
    /// The span kind or role name, for example emphasis or character.
    pub name: String,
    /// Start in Unicode scalar values; an astral character counts once.
    pub position: u32,
    /// Number of Unicode scalars. Zero is a metadata marker.
    pub length: u32,
    /// Typed attribute properties: only string, finite number or boolean, never nested data or null.
    pub properties: Map<OneOf<String, OneOf<f64, bool>>>,
}
```

<sub>Module `ui` line 247</sub>
