<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`render`](../render.md) · [index](../index.md)

<a id="fn-sprite"></a>

### `og.render.sprite`

Draw a sprite this frame. Systems and commands may call it; the list is cleared at every tick, so submit it every tick the sprite should show.

Also known as: draw a 2D image, immediate sprite, blit

```ts
og.render.sprite(world: World, desc?: SpriteDesc): Result<void>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world whose renderer draws it. |
| `desc` | `SpriteDesc` | yes | The texture, placement, region and colour. |

**Returns** `Result<void>`: Refused for a dead texture.

Binding symbol `og_render_sprite` · publish builds: kept

```rust
/// Draw a sprite this frame. Systems and commands may call it; the list is cleared at every tick, so submit it every tick the sprite should show.
#[og::aliases("draw a 2D image, immediate sprite, blit")]
#[og::returns("Refused for a dead texture.")]
pub fn sprite(
    /// The world whose renderer draws it.
    world: World,
    /// The texture, placement, region and colour.
    desc: SpriteDesc,
) -> Result<Void> {
}
```

<sub>Module `render` line 2956</sub>
