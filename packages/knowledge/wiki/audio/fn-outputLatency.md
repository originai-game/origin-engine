<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`audio`](../audio.md) · [index](../index.md)

<a id="fn-outputLatency"></a>

### `og.audio.outputLatency`

How long after its world time a sample leaves the speaker, as the host reports it: on the web the AudioContext's baseLatency and outputLatency and the worklet ring's buffer, natively the device's latency and the mixer's buffer; 0 headless. Host input, written to og.Audio between ticks, so a replay carries it.

Inside a system og.Audio must be among its reads or writes.

```ts
og.audio.outputLatency(world: World): number
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world. |

**Returns** `number`: Seconds; 0 headless.

Binding symbol `og_audio_output_latency` · publish builds: kept

```rust
/// How long after its world time a sample leaves the speaker, as the host reports it: on the web the AudioContext's baseLatency and outputLatency and the worklet ring's buffer, natively the device's latency and the mixer's buffer; 0 headless. Host input, written to og.Audio between ticks, so a replay carries it.
/// Inside a system og.Audio must be among its reads or writes.
#[og::custom]
#[og::returns("Seconds; 0 headless.")]
pub fn outputLatency(
    /// The world.
    world: World,
) -> f64 {
}
```

<sub>Module `audio` line 1006</sub>
