<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`story`](../story.md) · [index](../index.md)

<a id="fn-quest"></a>

### `og.story.quest`

A started quest as the log shows it.

```ts
og.story.quest(world: World, id: string): QuestView | null
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world. |
| `id` | `string` | no | The quest's id. |

**Returns** `QuestView | null`: Null for a quest not started.

Binding symbol `og_story_quest` · publish builds: kept

```rust
/// A started quest as the log shows it.
#[og::returns("Null for a quest not started.")]
pub fn quest(
    /// The world.
    world: World,
    /// The quest's id.
    id: String,
) -> Option<QuestView> {
}
```

<sub>Module `story` line 672</sub>
