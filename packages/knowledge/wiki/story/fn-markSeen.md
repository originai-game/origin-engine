<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`story`](../story.md) · [index](../index.md)

<a id="fn-markSeen"></a>

### `og.story.markSeen`

The player looked at a quest: clear QuestView.isNew and updated.

```ts
og.story.markSeen(world: World, id: string): boolean
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world. |
| `id` | `string` | no | The quest's id. |

**Returns** `boolean`: False for a quest not started.

Binding symbol `og_story_mark_seen` · publish builds: kept

```rust
/// The player looked at a quest: clear QuestView.isNew and updated.
#[og::returns("False for a quest not started.")]
pub fn markSeen(
    /// The world.
    world: World,
    /// The quest's id.
    id: String,
) -> bool {
}
```

<sub>Module `story` line 701</sub>
