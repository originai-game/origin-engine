<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`shared`](../shared.md) · [index](../index.md)

<a id="fn-events"></a>

### `og.shared.events`

The events delivered this tick, in the order they arrived, each with `from` set to its sender's og.RemoteAvatar when the component has that field. Callable from a system.

```ts
og.shared.events<C extends AnyComponent>(world: World, component: C): Result<readonly Value<C>[]>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world. |
| `component` | `C` | no | The event component og.shared.shape named. |

**Returns** `Result<readonly Value<C>[]>`: Refused for another component than the shape's.

Binding symbol `og_shared_events` · publish builds: kept

```rust
/// The events delivered this tick, in the order they arrived, each with `from` set to its sender's og.RemoteAvatar when the component has that field. Callable from a system.
#[og::returns("Refused for another component than the shape's.")]
pub fn events<C: AnyComponent>(
    /// The world.
    world: World,
    /// The event component og.shared.shape named.
    component: C,
) -> Result<List<Value<C>>> {
}
```

<sub>Module `shared` line 319</sub>
