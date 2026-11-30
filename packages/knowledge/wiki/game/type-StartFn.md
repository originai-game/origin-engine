<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`game`](../game.md) · [index](../index.md)

<a id="type-StartFn"></a>

### `StartFn` (callback)

The game's setup: called once before the first tick, after GameDesc.scene has spawned. Spawn, insert, load and set resources here; systems then only read and write their views.

Game code supplies this function.

```ts
type StartFn = (world: World) => void
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world. |

```rust
/// The game's setup: called once before the first tick, after GameDesc.scene has spawned. Spawn, insert, load and set resources here; systems then only read and write their views.
#[og::callback]
pub fn StartFn(
    /// The world.
    world: World,
) {
}
```

<sub>Module `game` line 497</sub>
