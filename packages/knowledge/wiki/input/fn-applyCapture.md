<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`input`](../input.md) · [index](../index.md)

<a id="fn-applyCapture"></a>

### `og.input.applyCapture`

Apply what the capture took: og.input.rebind with its slot and binding.

```ts
og.input.applyCapture(world: World, policy?: ConflictPolicy): Result<RebindAnswer>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world. |
| `policy` | `ConflictPolicy` | yes | What to do with a conflict; omitted is refuse. |

**Returns** `Result<RebindAnswer>`: Refused when no capture is done.

Binding symbol `og_input_apply_capture` · publish builds: kept

```rust
/// Apply what the capture took: og.input.rebind with its slot and binding.
#[og::returns("Refused when no capture is done.")]
pub fn applyCapture(
    /// The world.
    world: World,
    /// What to do with a conflict; omitted is refuse.
    #[og::optional]
    policy: ConflictPolicy,
) -> Result<RebindAnswer> {
}
```

<sub>Module `input` line 613</sub>
