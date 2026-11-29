<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`story`](../story.md) · [index](../index.md)

<a id="type-StartDesc"></a>

### `StartDesc` (desc struct)

A conversation to start.

A desc: every field may be omitted and takes its default; `{}` is valid.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `dialogue` | `string` | `""` | — | — | — | The dialogue's name (StoryAsset.name). |
| `node` | `string` | `""` | — | — | — | The node to start at (empty: the first non-bark Yarn node). |
| `cast` | `WireValue` | `null` | — | — | — | Speaker ids to the entities playing them, `{ smith: entity }`: SpeakerView.entity (for a speech bubble or a camera). |
| `vars` | `WireValue` | `null` | — | — | — | Starting values for #og-local variables, `{ mood: 2 }`. |
| `hold` | `string` | `""` | — | — | — | A node header, such as `og-flow`: entering a node that has it holds the conversation there (DialogueView.held) until og.story.advance runs the node. Empty: never. og.flow starts its conversation with `og-flow`. |

```rust
/// A conversation to start.
#[og::desc]
pub struct StartDesc {
    /// The dialogue's name (StoryAsset.name).
    pub dialogue: String,
    /// The node to start at (empty: the first non-bark Yarn node).
    pub node: String,
    /// Speaker ids to the entities playing them, `{ smith: entity }`: SpeakerView.entity (for a speech bubble or a camera).
    pub cast: WireValue,
    /// Starting values for #og-local variables, `{ mood: 2 }`.
    pub vars: WireValue,
    /// A node header, such as `og-flow`: entering a node that has it holds the conversation there (DialogueView.held) until og.story.advance runs the node. Empty: never. og.flow starts its conversation with `og-flow`.
    pub hold: String,
}
```

<sub>Module `story` line 121</sub>
