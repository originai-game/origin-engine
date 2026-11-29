<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`input`](../input.md) · [index](../index.md)

<a id="fn-capture"></a>

### `og.input.capture`

Where the capture is: active while it waits, done with the control it took, its binding and the conflicts applying it would meet, or cancelled.

```ts
og.input.capture(world: World): CaptureState
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world. |

**Returns** `CaptureState`.

Binding symbol `og_input_capture` · publish builds: kept

```rust
/// Where the capture is: active while it waits, done with the control it took, its binding and the conflicts applying it would meet, or cancelled.
pub fn capture(
    /// The world.
    world: World,
) -> CaptureState {
}
```

<sub>Module `input` line 624</sub>
