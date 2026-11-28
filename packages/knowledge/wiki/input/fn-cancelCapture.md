<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`input`](../input.md) · [index](../index.md)

<a id="fn-cancelCapture"></a>

### `og.input.cancelCapture`

Stop a capture without taking anything.

```ts
og.input.cancelCapture(world: World): void
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world. |

**Returns** `void`.

Binding symbol `og_input_cancel_capture` · publish builds: kept

```rust
/// Stop a capture without taking anything.
pub fn cancelCapture(
    /// The world.
    world: World,
) {
}
```

<sub>Module `input` line 606</sub>
