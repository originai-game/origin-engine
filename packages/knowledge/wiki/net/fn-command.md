<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`net`](../net.md) · [index](../index.md)

<a id="fn-command"></a>

### `og.net.command`

Give a command for this peer's player: in lockstep, for the tick inputDelayTicks ticks on (with this tick's input), sent once and read on every peer by og.net.commands at that tick; alone, or with lockstep off, at the next tick. Given while a rollback re-simulates a tick it is ignored (its first run gave it already). Callable from a system.

```ts
og.net.command<C extends AnyComponent>(world: World, component: C, value: Partial<Value<C>>): Result<void>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world. |
| `component` | `C` | no | The command component og.net.shape named. |
| `value` | `Partial<Value<C>>` | no | Its fields (`player` is the engine's). |

**Returns** `Result<void>`: Refused with no command shape, for another component, or past maxCommands this tick.

Binding symbol `og_net_command` · publish builds: kept

```rust
/// Give a command for this peer's player: in lockstep, for the tick inputDelayTicks ticks on (with this tick's input), sent once and read on every peer by og.net.commands at that tick; alone, or with lockstep off, at the next tick. Given while a rollback re-simulates a tick it is ignored (its first run gave it already). Callable from a system.
#[og::returns(
    "Refused with no command shape, for another component, or past maxCommands this tick."
)]
pub fn command<C: AnyComponent>(
    /// The world.
    world: World,
    /// The command component og.net.shape named.
    component: C,
    /// Its fields (`player` is the engine's).
    value: Partial<Value<C>>,
) -> Result<Void> {
}
```

<sub>Module `net` line 276</sub>
