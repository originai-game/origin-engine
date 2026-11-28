<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`flow`](../flow.md) · [index](../index.md)

<a id="type-FlowInfo"></a>

### `FlowInfo` (struct)

What og.flow.load prepared.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `dialogue` | `string` | `""` | — | — | — | The dialogue. |
| `segments` | `readonly string[]` | `[]` | — | — | — | Its flow nodes (those with `og-flow`), in file order. |
| `chapters` | `readonly string[]` | `[]` | — | — | — | Its chapters' i18n keys (`og-flow-chapter`), in file order. |
| `endings` | `readonly string[]` | `[]` | — | — | — | Its endings (`og-flow-ending`), in file order. |

```rust
/// What og.flow.load prepared.
pub struct FlowInfo {
    /// The dialogue.
    pub dialogue: String,
    /// Its flow nodes (those with `og-flow`), in file order.
    pub segments: List<String>,
    /// Its chapters' i18n keys (`og-flow-chapter`), in file order.
    pub chapters: List<String>,
    /// Its endings (`og-flow-ending`), in file order.
    pub endings: List<String>,
}
```

<sub>Module `flow` line 19</sub>
