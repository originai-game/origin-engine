<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`story`](../story.md) · [index](../index.md)

<a id="fn-history"></a>

### `og.story.history`

A conversation's lines so far, oldest first, with the choice made on each (a VN backlog).

```ts
og.story.history(world: World, conversation: number): readonly StoryLine[]
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world. |
| `conversation` | `number` | no | The conversation. |

**Returns** `readonly StoryLine[]`: Empty for an unknown conversation.

Binding symbol `og_story_history` · publish builds: kept

```rust
/// A conversation's lines so far, oldest first, with the choice made on each (a VN backlog).
#[og::returns("Empty for an unknown conversation.")]
pub fn history(
    /// The world.
    world: World,
    /// The conversation.
    conversation: u32,
) -> List<StoryLine> {
}
```

<sub>Module `story` line 504</sub>
