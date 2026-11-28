<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`story`](../story.md) · [index](../index.md)

<a id="fn-start"></a>

### `og.story.start`

Start a conversation: it runs to its first line (or its choices) now, and og.DialogueShown is sent the next tick. Several may run at once.

```ts
og.story.start(world: World, desc?: StartDesc): Result<number>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world. |
| `desc` | `StartDesc` | yes | The dialogue, and optionally the node, cast and starting variables. |

**Returns** `Result<number>`: The conversation, or why not: an unloaded dialogue, an unknown node, speaker or variable.

Binding symbol `og_story_start` · publish builds: kept

```rust
/// Start a conversation: it runs to its first line (or its choices) now, and og.DialogueShown is sent the next tick. Several may run at once.
#[og::returns(
    "The conversation, or why not: an unloaded dialogue, an unknown node, speaker or variable."
)]
pub fn start(
    /// The world.
    world: World,
    /// The dialogue, and optionally the node, cast and starting variables.
    desc: StartDesc,
) -> Result<u32> {
}
```

<sub>Module `story` line 470</sub>
