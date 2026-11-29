<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`render`](../render.md) · [index](../index.md)

<a id="fn-floatingText"></a>

### `og.render.floatingText`

Spawn a floating text (damage numbers, +coins, `blocked`). It lives `lifetime` seconds of scaled time on its own; systems and commands may call it.

```ts
og.render.floatingText(world: World, desc?: FloatingTextDesc): Result<void>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world whose renderer draws it. |
| `desc` | `FloatingTextDesc` | yes | The text, the point and the style. |

**Returns** `Result<void>`: Refused for a dead font, or no font when the UI has none.

Binding symbol `og_render_floating_text` · publish builds: kept

```rust
/// Spawn a floating text (damage numbers, +coins, `blocked`). It lives `lifetime` seconds of scaled time on its own; systems and commands may call it.
#[og::returns("Refused for a dead font, or no font when the UI has none.")]
pub fn floatingText(
    /// The world whose renderer draws it.
    world: World,
    /// The text, the point and the style.
    desc: FloatingTextDesc,
) -> Result<Void> {
}
```

<sub>Module `render` line 3195</sub>
