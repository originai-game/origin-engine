<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`story`](../story.md) · [index](../index.md)

<a id="fn-setStage"></a>

### `og.story.setStage`

Move an active quest to a stage, its counts cleared.

```ts
og.story.setStage(world: World, quest: string, stage: string): Result<boolean>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world. |
| `quest` | `string` | no | The quest's id. |
| `stage` | `string` | no | The stage's id. |

**Returns** `Result<boolean>`: False when it is not active or already there. Refused for an unknown quest or stage.

Binding symbol `og_story_set_stage` · publish builds: kept

```rust
/// Move an active quest to a stage, its counts cleared.
#[og::returns(
    "False when it is not active or already there. Refused for an unknown quest or stage."
)]
pub fn setStage(
    /// The world.
    world: World,
    /// The quest's id.
    quest: String,
    /// The stage's id.
    stage: String,
) -> Result<bool> {
}
```

<sub>Module `story` line 638</sub>
