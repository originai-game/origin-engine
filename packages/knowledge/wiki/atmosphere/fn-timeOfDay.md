<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`atmosphere`](../atmosphere.md) · [index](../index.md)

<a id="fn-timeOfDay"></a>

### `og.atmosphere.timeOfDay`

The DayNight clock at the current tick, in hours from 0 to 24 (its start when the cycle is off): start plus og.Time.elapsed times speed, in f64, so it compares exactly with an hour a game keeps in a JavaScript number. For lamps that light at dusk and shops that close at night. Inside a system, declare og.DayNight among its reads: undeclared, the read is refused, logged once, and answers NaN.

```ts
og.atmosphere.timeOfDay(world: World): number
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world. |

**Returns** `number`.

Binding symbol `og_atmosphere_time_of_day` · publish builds: kept

```rust
/// The DayNight clock at the current tick, in hours from 0 to 24 (its start when the cycle is off): start plus og.Time.elapsed times speed, in f64, so it compares exactly with an hour a game keeps in a JavaScript number. For lamps that light at dusk and shops that close at night. Inside a system, declare og.DayNight among its reads: undeclared, the read is refused, logged once, and answers NaN.
pub fn timeOfDay(
    /// The world.
    world: World,
) -> f64 {
}
```

<sub>Module `atmosphere` line 809</sub>
