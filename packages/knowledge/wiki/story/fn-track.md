<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`story`](../story.md) · [index](../index.md)

<a id="fn-track"></a>

### `og.story.track`

Show a quest in the HUD tracker, or stop showing it.

```ts
og.story.track(world: World, id: string, on: boolean): boolean
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world. |
| `id` | `string` | no | The quest's id. |
| `on` | `boolean` | no | Tracked. |

**Returns** `boolean`: False for a quest not started.

Binding symbol `og_story_track` · publish builds: kept

```rust
/// Show a quest in the HUD tracker, or stop showing it.
#[og::returns("False for a quest not started.")]
pub fn track(
    /// The world.
    world: World,
    /// The quest's id.
    id: String,
    /// Tracked.
    on: bool,
) -> bool {
}
```

<sub>Module `story` line 689</sub>
