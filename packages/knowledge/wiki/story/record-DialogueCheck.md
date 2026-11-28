<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`story`](../story.md) · [index](../index.md)

<a id="record-DialogueCheck"></a>

### `og.DialogueCheck` (event)

An active check was rolled (d20 plus the stat against the target): reveal the roll. Sent the tick after.

Token `og.DialogueCheck`, registered under the schema name `og.DialogueCheck`; its value type is `DialogueCheck`.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `conversation` | `number` | `0` | — | — | — | The conversation. |
| `stat` | `string` | `""` | — | — | — | The variable read as the stat. |
| `target` | `number` | `0` | — | — | — | What the roll plus the stat had to reach. |
| `roll` | `number` | `0` | — | — | — | The d20, 1 to 20. |
| `passed` | `boolean` | `false` | — | — | — | Whether roll + stat reached the target. |

```rust
/// An active check was rolled (d20 plus the stat against the target): reveal the roll. Sent the tick after.
#[og::event]
pub struct DialogueCheck {
    /// The conversation.
    pub conversation: u32,
    /// The variable read as the stat.
    pub stat: String,
    /// What the roll plus the stat had to reach.
    pub target: f32,
    /// The d20, 1 to 20.
    pub roll: u32,
    /// Whether roll + stat reached the target.
    pub passed: bool,
}
```

<sub>Module `story` line 59</sub>
