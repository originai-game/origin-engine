<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`input`](../input.md) · [index](../index.md)

<a id="fn-isActionJustPressed"></a>

### `og.input.isActionJustPressed`

Whether an action went down this tick.

Also known as: button down this frame, GetButtonDown, is_action_just_pressed

```ts
og.input.isActionJustPressed(world: World, name: string): boolean
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world. |
| `name` | `string` | no | The action. |

**Returns** `boolean`.

Binding symbol `og_input_is_action_just_pressed` · publish builds: kept

```rust
/// Whether an action went down this tick.
#[og::aliases("button down this frame, GetButtonDown, is_action_just_pressed")]
pub fn isActionJustPressed(
    /// The world.
    world: World,
    /// The action.
    name: String,
) -> bool {
}
```

<sub>Module `input` line 446</sub>
