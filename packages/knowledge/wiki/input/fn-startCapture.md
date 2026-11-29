<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`input`](../input.md) · [index](../index.md)

<a id="fn-startCapture"></a>

### `og.input.startCapture`

Start capturing the player's next input for a slot of an action (a controls screen's "press a key"): read og.input.capture each tick until it is done or cancelled, then og.input.applyCapture.

```ts
og.input.startCapture(world: World, desc?: CaptureDesc): Result<void>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world. |
| `desc` | `CaptureDesc` | yes | The action, slot, part and the devices it takes. |

**Returns** `Result<void>`: Refused for an unknown or locked action, a slot or part a rebinding would refuse, or a cancel control that names none.

Binding symbol `og_input_start_capture` · publish builds: kept

```rust
/// Start capturing the player's next input for a slot of an action (a controls screen's "press a key"): read og.input.capture each tick until it is done or cancelled, then og.input.applyCapture.
#[og::returns(
    "Refused for an unknown or locked action, a slot or part a rebinding would refuse, or a cancel control that names none."
)]
pub fn startCapture(
    /// The world.
    world: World,
    /// The action, slot, part and the devices it takes.
    desc: CaptureDesc,
) -> Result<Void> {
}
```

<sub>Module `input` line 612</sub>
