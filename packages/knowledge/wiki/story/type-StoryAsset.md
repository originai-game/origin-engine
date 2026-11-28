<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`story`](../story.md) · [index](../index.md)

<a id="type-StoryAsset"></a>

### `StoryAsset` (struct)

A loaded dialogue or quest.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `kind` | `string` | `""` | — | — | — | dialogue or quest. |
| `name` | `string` | `""` | — | — | — | A dialogue's name or a quest's id: what og.story.start and og.story.startQuest take. |
| `nodes` | `readonly string[]` | `[]` | — | — | — | A dialogue's nodes, in order (a quest: its stages). |
| `speakers` | `readonly string[]` | `[]` | — | — | — | A dialogue's speakers (a quest: none). |
| `variables` | `readonly string[]` | `[]` | — | — | — | Declared variables: Yarn declarations are global unless listed in a #og-local file tag. |

```rust
/// A loaded dialogue or quest.
pub struct StoryAsset {
    /// dialogue or quest.
    pub kind: String,
    /// A dialogue's name or a quest's id: what og.story.start and og.story.startQuest take.
    pub name: String,
    /// A dialogue's nodes, in order (a quest: its stages).
    pub nodes: List<String>,
    /// A dialogue's speakers (a quest: none).
    pub speakers: List<String>,
    /// Declared variables: Yarn declarations are global unless listed in a #og-local file tag.
    pub variables: List<String>,
}
```

<sub>Module `story` line 107</sub>
