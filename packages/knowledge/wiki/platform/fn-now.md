<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`platform`](../platform.md) · [index](../index.md)

<a id="fn-now"></a>

### `og.platform.now`

The host's wall-clock time, UTC milliseconds since 1970, as of this tick: what the host last told the engine (when it attached, and with every answer, applied at a tick's start like the answers) moved on by the ticks since. The one wall-clock read game code may make: it is host input, so a replay with the same answers gives the same values.

Also known as: real time, wall clock, date, server time, calendar day, daily reward clock

```ts
og.platform.now(world: World): number
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world. |

**Returns** `number`: UTC milliseconds; 0 until a host has told the time (`none`).

Binding symbol `og_platform_now` · publish builds: kept

```rust
/// The host's wall-clock time, UTC milliseconds since 1970, as of this tick: what the host last told the engine (when it attached, and with every answer, applied at a tick's start like the answers) moved on by the ticks since. The one wall-clock read game code may make: it is host input, so a replay with the same answers gives the same values.
#[og::aliases("real time, wall clock, date, server time, calendar day, daily reward clock")]
#[og::returns("UTC milliseconds; 0 until a host has told the time (`none`).")]
pub fn now(
    /// The world.
    world: World,
) -> f64 {
}
```

<sub>Module `platform` line 775</sub>
