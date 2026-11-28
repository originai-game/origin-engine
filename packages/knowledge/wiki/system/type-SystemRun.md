<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`system`](../system.md) · [index](../index.md)

<a id="type-SystemRun"></a>

### `SystemRun` (callback)

A system's body. It is called once per tick; loop over `q.archetypes()`, then over rows.

Game code supplies this function.

```ts
type SystemRun = (q: Query, time: Time, world: World) => void
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `q` | `Query` | no | The archetypes matching the declared components. |
| `time` | `Time` | no | The Time resource for this tick. |
| `world` | `World` | no | The world, for resources, events and structural changes. |

```rust
/// A system's body. It is called once per tick; loop over `q.archetypes()`, then over rows.
#[og::callback]
pub fn SystemRun(
    /// The archetypes matching the declared components.
    q: Query,
    /// The Time resource for this tick.
    time: Time,
    /// The world, for resources, events and structural changes.
    world: World,
) {
}
```

<sub>Module `system` line 114</sub>
