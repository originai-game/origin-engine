<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`story`](../story.md) · [index](../index.md)

<a id="fn-progress"></a>

### `og.story.progress`

Count toward an objective of an active quest's current stage (a wolf killed, a herb picked); the stage advances when its objectives are done.

```ts
og.story.progress(world: World, quest: string, objective: string, amount?: number): boolean
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world. |
| `quest` | `string` | no | The quest's id. |
| `objective` | `string` | no | The objective's id. |
| `amount` | `number` | yes | How many (default 1). |

**Returns** `boolean`: False when the quest is not active or its stage has no such objective.

Binding symbol `og_story_progress` · publish builds: kept

```rust
/// Count toward an objective of an active quest's current stage (a wolf killed, a herb picked); the stage advances when its objectives are done.
#[og::returns("False when the quest is not active or its stage has no such objective.")]
pub fn progress(
    /// The world.
    world: World,
    /// The quest's id.
    quest: String,
    /// The objective's id.
    objective: String,
    /// How many (default 1).
    #[og::optional]
    amount: u32,
) -> bool {
}
```

<sub>Module `story` line 623</sub>
