<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`story`](../story.md) · [index](../index.md)

<a id="fn-bark"></a>

### `og.story.bark`

Ask an entity to bark a line of a topic: at the og.story system's next run, of that topic's barks whose `when` holds (it may read the world: `self.Health.hp`, `Game.alarm`) and whose cooldowns are over, the highest priority is said, ties drawn by weight on the story's stream; og.BarkSaid follows. Nothing is said when none qualifies, or the entity is saying a bark of equal or higher priority.

```ts
og.story.bark(world: World, desc?: BarkDesc): Result<void>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world. |
| `desc` | `BarkDesc` | yes | Who and which topic. |

**Returns** `Result<void>`: Refused for a topic no loaded dialogue has.

Binding symbol `og_story_bark` · publish builds: kept

```rust
/// Ask an entity to bark a line of a topic: at the og.story system's next run, of that topic's barks whose `when` holds (it may read the world: `self.Health.hp`, `Game.alarm`) and whose cooldowns are over, the highest priority is said, ties drawn by weight on the story's stream; og.BarkSaid follows. Nothing is said when none qualifies, or the entity is saying a bark of equal or higher priority.
#[og::returns("Refused for a topic no loaded dialogue has.")]
pub fn bark(
    /// The world.
    world: World,
    /// Who and which topic.
    desc: BarkDesc,
) -> Result<Void> {
}
```

<sub>Module `story` line 555</sub>
