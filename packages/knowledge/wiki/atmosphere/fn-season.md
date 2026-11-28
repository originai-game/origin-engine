<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`atmosphere`](../atmosphere.md) · [index](../index.md)

<a id="fn-season"></a>

### `og.atmosphere.season`

The time of year at the current tick, from og.Season: its defaults in a world that has none, the date at its start while it is disabled. For lamps that light at sunset, snow that should fall instead of rain, crops and festivals. Inside a system, declare og.Season among its reads, and og.DayNight for the hour's temperature: an undeclared one is refused and logged once, and the answer is then og.Season's defaults, or the day's mean temperature.

```ts
og.atmosphere.season(world: World): SeasonInfo
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world. |

**Returns** `SeasonInfo`.

Binding symbol `og_atmosphere_season` · publish builds: kept

```rust
/// The time of year at the current tick, from og.Season: its defaults in a world that has none, the date at its start while it is disabled. For lamps that light at sunset, snow that should fall instead of rain, crops and festivals. Inside a system, declare og.Season among its reads, and og.DayNight for the hour's temperature: an undeclared one is refused and logged once, and the answer is then og.Season's defaults, or the day's mean temperature.
pub fn season(
    /// The world.
    world: World,
) -> SeasonInfo {
}
```

<sub>Module `atmosphere` line 847</sub>
