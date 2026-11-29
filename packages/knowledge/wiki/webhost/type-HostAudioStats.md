<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`webhost`](../webhost.md) · [index](../index.md)

<a id="type-HostAudioStats"></a>

### `HostAudioStats` (struct)

Counters from a host audio sink and decode bank. Sink-specific fields are absent on other sinks.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `mode` | `string` | `""` | — | — | optional | Native sink mode; absent for the web's driven mixer. |
| `sampleRate` | `number` | `0` | — | — | — | Output sample rate, or zero for a null sink. |
| `packets` | `number` | `0` | — | — | optional | Command packets consumed by a headless sink. |
| `plays` | `number` | `0` | — | — | optional | Play commands consumed by a headless sink. |
| `resyncs` | `number` | `0` | — | — | optional | Stream resynchronizations consumed by a headless sink. |
| `receivedHash` | `string` | `""` | — | — | optional | Hash of the headless sink's command stream, in hexadecimal. |
| `device` | `string` | `""` | — | — | optional | Native output device name. |
| `reanchors` | `number` | `0` | — | — | optional | Native device clock reanchors. |
| `frames` | `number` | `0` | — | — | — | Stereo frames rendered. |
| `commands` | `number` | `0` | — | — | — | Commands consumed. |
| `voices` | `number` | `0` | — | — | — | Active voices. |
| `voicesPeak` | `number` | `0` | — | — | — | Most voices active at once. |
| `late` | `number` | `0` | — | — | — | Commands received after their intended sample. |
| `limited` | `number` | `0` | — | — | — | Samples limited by the output limiter. |
| `skipped` | `number` | `0` | — | — | optional | Frames skipped to catch the web mixer up to the world. |
| `dropped` | `number` | `0` | — | — | — | Commands dropped by the link. |
| `behind` | `number` | `0` | — | — | optional | Frames the web mixer remains behind the world. |
| `decodedAhead` | `number` | `0` | — | — | — | Frames decoded ahead of playback. |
| `decodeMisses` | `number` | `0` | — | — | — | Frames decoded at playback because decode-ahead missed them. |
| `decodeQueued` | `number` | `0` | — | — | — | Decode jobs waiting. |
| `decodeInFlight` | `number` | `0` | — | — | optional | Decode jobs dispatched to a web decoder Worker. |

```rust
/// Counters from a host audio sink and decode bank. Sink-specific fields are absent on other sinks.
pub struct HostAudioStats {
    /// Native sink mode; absent for the web's driven mixer.
    #[og::optional]
    pub mode: String,
    /// Output sample rate, or zero for a null sink.
    pub sampleRate: u32,
    /// Command packets consumed by a headless sink.
    #[og::optional]
    pub packets: f64,
    /// Play commands consumed by a headless sink.
    #[og::optional]
    pub plays: f64,
    /// Stream resynchronizations consumed by a headless sink.
    #[og::optional]
    pub resyncs: f64,
    /// Hash of the headless sink's command stream, in hexadecimal.
    #[og::optional]
    pub receivedHash: String,
    /// Native output device name.
    #[og::optional]
    pub device: String,
    /// Native device clock reanchors.
    #[og::optional]
    pub reanchors: f64,
    /// Stereo frames rendered.
    pub frames: f64,
    /// Commands consumed.
    pub commands: f64,
    /// Active voices.
    pub voices: f64,
    /// Most voices active at once.
    pub voicesPeak: f64,
    /// Commands received after their intended sample.
    pub late: f64,
    /// Samples limited by the output limiter.
    pub limited: f64,
    /// Frames skipped to catch the web mixer up to the world.
    #[og::optional]
    pub skipped: f64,
    /// Commands dropped by the link.
    pub dropped: f64,
    /// Frames the web mixer remains behind the world.
    #[og::optional]
    pub behind: f64,
    /// Frames decoded ahead of playback.
    pub decodedAhead: f64,
    /// Frames decoded at playback because decode-ahead missed them.
    pub decodeMisses: f64,
    /// Decode jobs waiting.
    pub decodeQueued: f64,
    /// Decode jobs dispatched to a web decoder Worker.
    #[og::optional]
    pub decodeInFlight: f64,
}
```

<sub>Module `webhost` line 90</sub>
