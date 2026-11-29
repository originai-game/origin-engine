<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`story`](../story.md) · [index](../index.md)

<a id="fn-get"></a>

### `og.story.get`

A story variable (a `global` of any loaded dialogue or quest): its value, else its declared default.

```ts
og.story.get(world: World, name: string): WireValue
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world. |
| `name` | `string` | no | The variable. |

**Returns** `WireValue`: A number, a boolean, a string, or null for one nothing declares.

Binding symbol `og_story_get` · publish builds: kept

```rust
/// A story variable (a `global` of any loaded dialogue or quest): its value, else its declared default.
#[og::returns("A number, a boolean, a string, or null for one nothing declares.")]
pub fn get(
    /// The world.
    world: World,
    /// The variable.
    name: String,
) -> WireValue {
}
```

<sub>Module `story` line 583</sub>
