<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`story`](../story.md) · [index](../index.md)

<a id="fn-stop"></a>

### `og.story.stop`

End a conversation now (og.DialogueEnded if it was running) and forget it. An ended conversation stays viewable until it is stopped.

```ts
og.story.stop(world: World, conversation: number): boolean
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world. |
| `conversation` | `number` | no | The conversation. |

**Returns** `boolean`: False for an unknown conversation.

Binding symbol `og_story_stop` · publish builds: kept

```rust
/// End a conversation now (og.DialogueEnded if it was running) and forget it. An ended conversation stays viewable until it is stopped.
#[og::returns("False for an unknown conversation.")]
pub fn stop(
    /// The world.
    world: World,
    /// The conversation.
    conversation: u32,
) -> bool {
}
```

<sub>Module `story` line 545</sub>
