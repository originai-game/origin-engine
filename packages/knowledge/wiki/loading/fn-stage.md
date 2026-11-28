<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`loading`](../loading.md) · [index](../index.md)

<a id="fn-stage"></a>

### `og.loading.stage`

Report a stage of the game's loading: the web page sends it to the page as `og:stage` (and to the framing page), and the engine's splash shows its label and fraction. Presentation only: nothing a tick reads changes. Systems may call it.

```ts
og.loading.stage(world: World, desc?: LoadingStageDesc): Result<void>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world. |
| `desc` | `LoadingStageDesc` | yes | The stage, its fraction and its label. |

**Returns** `Result<void>`: Refused for a fraction outside 0 to 1.

Binding symbol `og_loading_stage` · publish builds: kept

```rust
/// Report a stage of the game's loading: the web page sends it to the page as `og:stage` (and to the framing page), and the engine's splash shows its label and fraction. Presentation only: nothing a tick reads changes. Systems may call it.
#[og::returns("Refused for a fraction outside 0 to 1.")]
pub fn stage(
    /// The world.
    world: World,
    /// The stage, its fraction and its label.
    desc: LoadingStageDesc,
) -> Result<Void> {
}
```

<sub>Module `loading` line 47</sub>
