<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`game`](../game.md) · [index](../index.md)

<a id="type-FactsFn"></a>

### `FactsFn` (callback)

The game's own facts for the probe's state(): a small JSON object, computed from the world without changing it.

Game code supplies this function.

```ts
type FactsFn = (world: World) => WireValue
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world, read only. |

```rust
/// The game's own facts for the probe's state(): a small JSON object, computed from the world without changing it.
#[og::callback]
pub fn FactsFn(
    /// The world, read only.
    world: World,
) -> WireValue {
}
```

<sub>Module `game` line 492</sub>
