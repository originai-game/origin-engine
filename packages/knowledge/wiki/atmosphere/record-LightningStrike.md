<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`atmosphere`](../atmosphere.md) · [index](../index.md)

<a id="record-LightningStrike"></a>

### `og.LightningStrike` (event)

Lightning struck, in the tick og.weather drew it (og.WeatherState.lightning): read in the systems after og.weather that tick, or the next tick's first.

Token `og.LightningStrike`, registered under the schema name `og.LightningStrike`; its value type is `LightningStrike`.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `position` | `Vector3` | `{ x: 0, y: 0, z: 0 }` | — | `m` | worldspace `world` | Where it landed: in the disc of og.WeatherState.lightningRadius around lightningCenter, at its height. |
| `strike` | `number` | `0` | — | — | — | Which strike it is, counting from 1 (og.WeatherState.strikes after it). |

```rust
/// Lightning struck, in the tick og.weather drew it (og.WeatherState.lightning): read in the systems after og.weather that tick, or the next tick's first.
#[og::event]
pub struct LightningStrike {
    /// Where it landed: in the disc of og.WeatherState.lightningRadius around lightningCenter, at its height.
    #[og::unit(m)]
    #[og::worldspace(world)]
    pub position: Vector3,
    /// Which strike it is, counting from 1 (og.WeatherState.strikes after it).
    pub strike: u32,
}
```

<sub>Module `atmosphere` line 661</sub>
