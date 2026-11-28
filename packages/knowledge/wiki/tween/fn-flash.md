<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`tween`](../tween.md) · [index](../index.md)

<a id="fn-flash"></a>

### `og.tween.flash`

Flash an entity towards a colour (white by default) and fade it back, the blink of a hit or of damage taken: its og.Sprite, its og.Mesh, or its og.Model (a glTF instance: this instance only, the others sharing its materials stay as they are). Cancels its earlier flash.

Also known as: hit flash, damage flash, blink, white flash, flicker

```ts
og.tween.flash(world: World, desc?: FlashDesc): Result<Tween>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world. |
| `desc` | `FlashDesc` | yes | The entity and the flash. |

**Returns** `Result<Tween>`: Refused for an entity with none of og.Sprite, og.Mesh and og.Model.

Binding symbol `og_tween_flash` · publish builds: kept

```rust
/// Flash an entity towards a colour (white by default) and fade it back, the blink of a hit or of damage taken: its og.Sprite, its og.Mesh, or its og.Model (a glTF instance: this instance only, the others sharing its materials stay as they are). Cancels its earlier flash.
#[og::aliases("hit flash, damage flash, blink, white flash, flicker")]
#[og::returns("Refused for an entity with none of og.Sprite, og.Mesh and og.Model.")]
pub fn flash(
    /// The world.
    world: World,
    /// The entity and the flash.
    desc: FlashDesc,
) -> Result<Tween> {
}
```

<sub>Module `tween` line 607</sub>
