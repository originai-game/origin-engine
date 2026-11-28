<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`story`](../story.md) · [index](../index.md)

<a id="type-QuestView"></a>

### `QuestView` (struct)

A quest as a quest log shows it.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `id` | `string` | `""` | — | — | — | Its id. |
| `title` | `string` | `""` | — | — | — | Its title, resolved in the active locale. |
| `summary` | `string` | `""` | — | — | — | The current stage's summary, else the quest's, resolved. |
| `category` | `string` | `""` | — | — | — | main, side, daily... (the log's tabs). |
| `stage` | `string` | `""` | — | — | — | The current stage's id. |
| `status` | `string` | `""` | — | — | — | active, completed or failed. |
| `tracked` | `boolean` | `false` | — | — | — | Shown in the HUD tracker (og.story.track; the first quest started is tracked). |
| `isNew` | `boolean` | `false` | — | — | — | Not looked at since it started (og.story.markSeen clears it). |
| `updated` | `boolean` | `false` | — | — | — | Changed since it was last looked at (og.story.markSeen clears it). |
| `updatedTick` | `number` | `0` | — | — | — | The tick it last changed (sort the log by recent). |
| `giver` | `string` | `""` | — | — | — | Who gave it, resolved (empty: nobody). |
| `region` | `string` | `""` | — | — | — | Where it is, resolved (empty: nowhere). |
| `marker` | `MarkerView \| null` | `null` | — | — | — | Where it points now. |
| `rewards` | `readonly RewardView[]` | `[]` | — | — | — | Its rewards. |
| `objectives` | `readonly ObjectiveView[]` | `[]` | — | — | — | The current stage's objectives. |

```rust
/// A quest as a quest log shows it.
pub struct QuestView {
    /// Its id.
    pub id: String,
    /// Its title, resolved in the active locale.
    pub title: String,
    /// The current stage's summary, else the quest's, resolved.
    pub summary: String,
    /// main, side, daily... (the log's tabs).
    pub category: String,
    /// The current stage's id.
    pub stage: String,
    /// active, completed or failed.
    pub status: String,
    /// Shown in the HUD tracker (og.story.track; the first quest started is tracked).
    pub tracked: bool,
    /// Not looked at since it started (og.story.markSeen clears it).
    pub isNew: bool,
    /// Changed since it was last looked at (og.story.markSeen clears it).
    pub updated: bool,
    /// The tick it last changed (sort the log by recent).
    pub updatedTick: u32,
    /// Who gave it, resolved (empty: nobody).
    pub giver: String,
    /// Where it is, resolved (empty: nowhere).
    pub region: String,
    /// Where it points now.
    pub marker: Option<MarkerView>,
    /// Its rewards.
    pub rewards: List<RewardView>,
    /// The current stage's objectives.
    pub objectives: List<ObjectiveView>,
}
```

<sub>Module `story` line 426</sub>
