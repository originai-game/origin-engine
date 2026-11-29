<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`story`](../story.md) · [index](../index.md)

<a id="type-StoryLine"></a>

### `StoryLine` (struct)

A line of a conversation's backlog.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `seq` | `number` | `0` | — | — | — | Its DialogueView.seq. |
| `node` | `string` | `""` | — | — | — | Its node. |
| `speaker` | `SpeakerView` | `{ id: "", name: "", entity: 0, portrait: "", expression: "", side: "" }` | — | — | — | Who said it. |
| `key` | `string` | `""` | — | — | — | Its i18n key. |
| `args` | `WireValue` | `null` | — | — | — | Its arguments. |
| `text` | `string` | `""` | — | — | — | The line, resolved in the active locale. |
| `spans` | `readonly TextSpan[]` | `[]` | — | — | — | Localized Yarn attributes in Unicode scalar offsets. |
| `voice` | `string` | `""` | — | — | — | Its voice clip (empty: none). |
| `seen` | `boolean` | `false` | — | — | — | It had been read before it was shown. |
| `chosen` | `ChosenView \| null` | `null` | — | — | — | The choice made on it, if any. |

```rust
/// A line of a conversation's backlog.
pub struct StoryLine {
    /// Its DialogueView.seq.
    pub seq: u32,
    /// Its node.
    pub node: String,
    /// Who said it.
    pub speaker: SpeakerView,
    /// Its i18n key.
    pub key: String,
    /// Its arguments.
    pub args: WireValue,
    /// The line, resolved in the active locale.
    pub text: String,
    /// Localized Yarn attributes in Unicode scalar offsets.
    pub spans: List<TextSpan>,
    /// Its voice clip (empty: none).
    pub voice: String,
    /// It had been read before it was shown.
    pub seen: bool,
    /// The choice made on it, if any.
    pub chosen: Option<ChosenView>,
}
```

<sub>Module `story` line 294</sub>
