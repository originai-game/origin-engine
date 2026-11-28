<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`story`](../story.md) · [index](../index.md)

<a id="fn-quests"></a>

### `og.story.quests`

Every started quest, in the order they started (a quest log).

```ts
og.story.quests(world: World): readonly QuestView[]
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world. |

**Returns** `readonly QuestView[]`.

Binding symbol `og_story_quests` · publish builds: kept

```rust
/// Every started quest, in the order they started (a quest log).
pub fn quests(
    /// The world.
    world: World,
) -> List<QuestView> {
}
```

<sub>Module `story` line 682</sub>
