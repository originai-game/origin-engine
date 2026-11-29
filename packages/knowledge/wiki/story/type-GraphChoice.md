<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`story`](../story.md) · [index](../index.md)

<a id="type-GraphChoice"></a>

### `GraphChoice` (struct)

A choice in a dialogue's graph.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `index` | `number` | `0` | — | — | — | Its ChoiceView.index. |
| `id` | `string` | `""` | — | — | — | Its id within the node. |
| `key` | `string` | `""` | — | — | — | Its i18n key. |
| `tags` | `WireValue` | `null` | — | — | — | Its hashtags, as ChoiceView.tags. |
| `to` | `readonly string[]` | `[]` | — | — | — | The nodes it may lead to: every node its body may jump to, through a check's #fail too. |

```rust
/// A choice in a dialogue's graph.
pub struct GraphChoice {
    /// Its ChoiceView.index.
    pub index: u32,
    /// Its id within the node.
    pub id: String,
    /// Its i18n key.
    pub key: String,
    /// Its hashtags, as ChoiceView.tags.
    pub tags: WireValue,
    /// The nodes it may lead to: every node its body may jump to, through a check's #fail too.
    pub to: List<String>,
}
```

<sub>Module `story` line 268</sub>
