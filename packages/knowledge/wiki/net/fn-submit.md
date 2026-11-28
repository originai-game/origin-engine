<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`net`](../net.md) · [index](../index.md)

<a id="fn-submit"></a>

### `og.net.submit`

Give this peer's player's input: in lockstep, for the tick inputDelayTicks ticks from the one running (sent to every peer when the tick ends); otherwise, for the next tick. It holds until the next call. Callable from a system.

```ts
og.net.submit(world: World, input?: InputDesc): Result<void>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world. |
| `input` | `InputDesc` | yes | The buttons and axes. |

**Returns** `Result<void>`: Refused for an axis that is not finite.

Binding symbol `og_net_submit` · publish builds: kept

```rust
/// Give this peer's player's input: in lockstep, for the tick inputDelayTicks ticks from the one running (sent to every peer when the tick ends); otherwise, for the next tick. It holds until the next call. Callable from a system.
#[og::returns("Refused for an axis that is not finite.")]
pub fn submit(
    /// The world.
    world: World,
    /// The buttons and axes.
    input: InputDesc,
) -> Result<Void> {
}
```

<sub>Module `net` line 242</sub>
