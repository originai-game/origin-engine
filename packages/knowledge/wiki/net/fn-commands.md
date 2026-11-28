<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`net`](../net.md) · [index](../index.md)

<a id="fn-commands"></a>

### `og.net.commands`

The commands every seat gave for the tick now running, the same list on every peer: by seat, then in the order given, each with `player` set to its seat. Empty without a command shape. Callable from a system.

```ts
og.net.commands<C extends AnyComponent>(world: World, component: C): Result<readonly Value<C>[]>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world. |
| `component` | `C` | no | The command component og.net.shape named. |

**Returns** `Result<readonly Value<C>[]>`: Refused for another component than the shape's.

Binding symbol `og_net_commands` · publish builds: kept

```rust
/// The commands every seat gave for the tick now running, the same list on every peer: by seat, then in the order given, each with `player` set to its seat. Empty without a command shape. Callable from a system.
#[og::returns("Refused for another component than the shape's.")]
pub fn commands<C: AnyComponent>(
    /// The world.
    world: World,
    /// The command component og.net.shape named.
    component: C,
) -> Result<List<Value<C>>> {
}
```

<sub>Module `net` line 290</sub>
