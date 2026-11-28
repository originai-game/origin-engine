<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`story`](../story.md) · [index](../index.md)

<a id="fn-completeQuest"></a>

### `og.story.completeQuest`

Complete an active quest now.

```ts
og.story.completeQuest(world: World, quest: string): Result<boolean>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world. |
| `quest` | `string` | no | The quest's id. |

**Returns** `Result<boolean>`: False when it is not active. Refused for a quest not loaded.

Binding symbol `og_story_complete_quest` · publish builds: kept

```rust
/// Complete an active quest now.
#[og::returns("False when it is not active. Refused for a quest not loaded.")]
pub fn completeQuest(
    /// The world.
    world: World,
    /// The quest's id.
    quest: String,
) -> Result<bool> {
}
```

<sub>Module `story` line 652</sub>
