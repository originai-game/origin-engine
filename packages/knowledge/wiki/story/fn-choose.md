<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`story`](../story.md) · [index](../index.md)

<a id="fn-choose"></a>

### `og.story.choose`

Take a choice: an active check rolls (og.DialogueCheck), then its indented Yarn body runs, or #fail redirects a missed roll. A settled choice is not executed again on restore.

```ts
og.story.choose(world: World, conversation: number, index: number): Result<void>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world. |
| `conversation` | `number` | no | The conversation. |
| `index` | `number` | no | ChoiceView.index, or 4294967295 for Yarn NoOptionSelected: continue past the option group without selecting an option. |

**Returns** `Result<void>`: Refused for a hidden or disabled choice, a conversation showing a line, or an unknown one.

Binding symbol `og_story_choose` · publish builds: kept

```rust
/// Take a choice: an active check rolls (og.DialogueCheck), then its indented Yarn body runs, or #fail redirects a missed roll. A settled choice is not executed again on restore.
#[og::returns(
    "Refused for a hidden or disabled choice, a conversation showing a line, or an unknown one."
)]
pub fn choose(
    /// The world.
    world: World,
    /// The conversation.
    conversation: u32,
    /// ChoiceView.index, or 4294967295 for Yarn NoOptionSelected: continue past the option group without selecting an option.
    index: u32,
) -> Result<Void> {
}
```

<sub>Module `story` line 531</sub>
