<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`story`](../story.md) · [index](../index.md)

<a id="record-DialogueEnded"></a>

### `og.DialogueEnded` (event)

A conversation ended: its top-level Yarn node returned, reached `<<stop>>`, or og.story.stop stopped it. Sent the tick after.

Token `og.DialogueEnded`, registered under the schema name `og.DialogueEnded`; its value type is `DialogueEnded`.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `conversation` | `number` | `0` | — | — | — | The conversation. |

```rust
/// A conversation ended: its top-level Yarn node returned, reached `<<stop>>`, or og.story.stop stopped it. Sent the tick after.
#[og::event]
pub struct DialogueEnded {
    /// The conversation.
    pub conversation: u32,
}
```

<sub>Module `story` line 52</sub>
