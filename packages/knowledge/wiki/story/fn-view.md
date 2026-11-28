<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`story`](../story.md) · [index](../index.md)

<a id="fn-view"></a>

### `og.story.view`

The current dialogue line and choices, with text and markup spans resolved in the active locale.

Also known as: dialogue line, conversation, dialog box, Yarn Spinner, Ink, line and choices

```ts
og.story.view(world: World, conversation: number): DialogueView | null
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world. |
| `conversation` | `number` | no | The conversation. |

**Returns** `DialogueView | null`: Null for a conversation that does not exist (never started, or stopped).

Binding symbol `og_story_view` · publish builds: kept

```rust
/// The current dialogue line and choices, with text and markup spans resolved in the active locale.
#[og::aliases("dialogue line, conversation, dialog box, Yarn Spinner, Ink, line and choices")]
#[og::returns("Null for a conversation that does not exist (never started, or stopped).")]
pub fn view(
    /// The world.
    world: World,
    /// The conversation.
    conversation: u32,
) -> Option<DialogueView> {
}
```

<sub>Module `story` line 482</sub>
