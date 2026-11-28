<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`story`](../story.md) · [index](../index.md)

<a id="record-Story"></a>

### `og.Story` (resource)

The story's counters (written by og.story; the story itself is a state block). Registered at the first og.story.load.

Token `og.Story`, registered under the schema name `og.Story`; its value type is `Story`.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `lines` | `number` | `0` | — | — | read only | Lines shown so far (DialogueView.seq of the latest). |
| `conversations` | `number` | `0` | — | — | read only | Conversations not yet ended. |
| `activeQuests` | `number` | `0` | — | — | read only | Quests started and not yet completed or failed. |

```rust
/// The story's counters (written by og.story; the story itself is a state block). Registered at the first og.story.load.
#[og::resource]
pub struct Story {
    /// Lines shown so far (DialogueView.seq of the latest).
    #[og::readonly]
    pub lines: u32,
    /// Conversations not yet ended.
    #[og::readonly]
    pub conversations: u32,
    /// Quests started and not yet completed or failed.
    #[og::readonly]
    pub activeQuests: u32,
}
```

<sub>Module `story` line 29</sub>
