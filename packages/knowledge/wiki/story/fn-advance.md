<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`story`](../story.md) · [index](../index.md)

<a id="fn-advance"></a>

### `og.story.advance`

Move a conversation past its line: it runs to the next line, its choices or its end.

```ts
og.story.advance(world: World, conversation: number): Result<void>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world. |
| `conversation` | `number` | no | The conversation. |

**Returns** `Result<void>`: Refused while it waits on choices, after it ended, or for an unknown conversation.

Binding symbol `og_story_advance` · publish builds: kept

```rust
/// Move a conversation past its line: it runs to the next line, its choices or its end.
#[og::returns("Refused while it waits on choices, after it ended, or for an unknown conversation.")]
pub fn advance(
    /// The world.
    world: World,
    /// The conversation.
    conversation: u32,
) -> Result<Void> {
}
```

<sub>Module `story` line 521</sub>
