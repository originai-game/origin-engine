<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`story`](../story.md) · [index](../index.md)

<a id="fn-set"></a>

### `og.story.set`

Set a story variable; quests whose conditions now hold advance.

```ts
og.story.set(world: World, name: string, value: WireValue): Result<void>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world. |
| `name` | `string` | no | The variable. |
| `value` | `WireValue` | no | A number, a boolean or a string. |

**Returns** `Result<void>`: Refused for another kind of value or a world without a loaded story.

Binding symbol `og_story_set` · publish builds: kept

```rust
/// Set a story variable; quests whose conditions now hold advance.
#[og::returns("Refused for another kind of value or a world without a loaded story.")]
pub fn set(
    /// The world.
    world: World,
    /// The variable.
    name: String,
    /// A number, a boolean or a string.
    value: WireValue,
) -> Result<Void> {
}
```

<sub>Module `story` line 593</sub>
