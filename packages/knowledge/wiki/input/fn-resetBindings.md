<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`input`](../input.md) · [index](../index.md)

<a id="fn-resetBindings"></a>

### `og.input.resetBindings`

Back to the defaults: one action's bindings and toggle, or (no action) every action's, and the pads' dead zones.

```ts
og.input.resetBindings(world: World, action?: string): Result<void>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world. |
| `action` | `string` | yes | The action; omitted is every action. |

**Returns** `Result<void>`.

Binding symbol `og_input_reset_bindings` · publish builds: kept

```rust
/// Back to the defaults: one action's bindings and toggle, or (no action) every action's, and the pads' dead zones.
pub fn resetBindings(
    /// The world.
    world: World,
    /// The action; omitted is every action.
    #[og::optional]
    action: String,
) -> Result<Void> {
}
```

<sub>Module `input` line 547</sub>
