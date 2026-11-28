<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`story`](../story.md) · [index](../index.md)

<a id="record-QuestUpdated"></a>

### `og.QuestUpdated` (event)

A quest started, counted, changed stage, completed or failed. Sent the tick after.

Token `og.QuestUpdated`, registered under the schema name `og.QuestUpdated`; its value type is `QuestUpdated`.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `quest` | `string` | `""` | — | — | — | The quest's id. |
| `status` | `string` | `""` | — | — | — | active, completed or failed. |

```rust
/// A quest started, counted, changed stage, completed or failed. Sent the tick after.
#[og::event]
pub struct QuestUpdated {
    /// The quest's id.
    pub quest: String,
    /// active, completed or failed.
    pub status: String,
}
```

<sub>Module `story` line 74</sub>
