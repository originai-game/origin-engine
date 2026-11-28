<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`net`](../net.md) · [index](../index.md)

<a id="fn-finalHash"></a>

### `og.net.finalHash`

The shared hash (og.net.hash) of the final world of `tick`, hex: the world every peer agrees on once each input for the ticks before it arrived, kept for the last 1024 final ticks while hashing (hashEveryTicks above 0). In lockstep every tick run is final; in rollback a tick is final some ticks after it first ran. Null before the tick is final, after it is no longer kept, or outside lockstep.

```ts
og.net.finalHash(world: World, tick: number): string | null
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world. |
| `tick` | `number` | no | The tick, in ticks: the world after tick - 1 ran, as og.Time.tick reads. |

**Returns** `string | null`.

Binding symbol `og_net_final_hash` · publish builds: kept

```rust
/// The shared hash (og.net.hash) of the final world of `tick`, hex: the world every peer agrees on once each input for the ticks before it arrived, kept for the last 1024 final ticks while hashing (hashEveryTicks above 0). In lockstep every tick run is final; in rollback a tick is final some ticks after it first ran. Null before the tick is final, after it is no longer kept, or outside lockstep.
pub fn finalHash(
    /// The world.
    world: World,
    /// The tick, in ticks: the world after tick - 1 ran, as og.Time.tick reads.
    tick: f64,
) -> Option<String> {
}
```

<sub>Module `net` line 314</sub>
