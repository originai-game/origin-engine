<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`story`](../story.md) · [index](../index.md)

<a id="fn-setSaliency"></a>

### `og.story.setSaliency`

Select this world's Yarn content strategy after loading its story. The strategy and view counts are saved with the story.

```ts
og.story.setSaliency(world: World, strategy: StorySaliency): Result<void>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world. |
| `strategy` | `StorySaliency` | no | The selection strategy. |

**Returns** `Result<void>`: Refused before a story is loaded or for an unknown strategy.

Binding symbol `og_story_set_saliency` · publish builds: kept

```rust
/// Select this world's Yarn content strategy after loading its story. The strategy and view counts are saved with the story.
#[og::returns("Refused before a story is loaded or for an unknown strategy.")]
pub fn setSaliency(
    /// The world.
    world: World,
    /// The selection strategy.
    strategy: StorySaliency,
) -> Result<Void> {
}
```

<sub>Module `story` line 19</sub>
