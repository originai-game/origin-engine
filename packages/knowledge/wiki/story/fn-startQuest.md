<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`story`](../story.md) · [index](../index.md)

<a id="fn-startQuest"></a>

### `og.story.startQuest`

Start a loaded quest at its first stage.

Also known as: begin quest, accept quest, quest start

```ts
og.story.startQuest(world: World, id: string): Result<boolean>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world. |
| `id` | `string` | no | The quest's id. |

**Returns** `Result<boolean>`: False when it had started before. Refused for a quest not loaded.

Binding symbol `og_story_start_quest` · publish builds: kept

```rust
/// Start a loaded quest at its first stage.
#[og::aliases("begin quest, accept quest, quest start")]
#[og::returns("False when it had started before. Refused for a quest not loaded.")]
pub fn startQuest(
    /// The world.
    world: World,
    /// The quest's id.
    id: String,
) -> Result<bool> {
}
```

<sub>Module `story` line 612</sub>
