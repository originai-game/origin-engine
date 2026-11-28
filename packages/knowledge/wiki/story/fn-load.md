<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`story`](../story.md) · [index](../index.md)

<a id="fn-load"></a>

### `og.story.load`

A cooked file.dialogue or file.quest asset. Loading again replaces it; stable ids preserve the conversation at its next step. The first load registers og.Story and its events, so call it in setup: inside a system it is refused until one load has run outside one.

```ts
og.story.load(world: World, path: string): Result<StoryAsset>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world. |
| `path` | `string` | no | The canonical asset, such as `base/story/smith`. |

**Returns** `Result<StoryAsset>`: Refused for a path that is not a cooked dialogue or quest.

Binding symbol `og_story_load` · publish builds: kept

```rust
/// A cooked file.dialogue or file.quest asset. Loading again replaces it; stable ids preserve the conversation at its next step. The first load registers og.Story and its events, so call it in setup: inside a system it is refused until one load has run outside one.
#[og::returns("Refused for a path that is not a cooked dialogue or quest.")]
pub fn load(
    /// The world.
    world: World,
    /// The canonical asset, such as `base/story/smith`.
    path: String,
) -> Result<StoryAsset> {
}
```

<sub>Module `story` line 460</sub>
