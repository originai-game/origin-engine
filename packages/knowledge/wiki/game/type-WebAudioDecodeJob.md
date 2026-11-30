<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`game`](../game.md) · [index](../index.md)

<a id="type-WebAudioDecodeJob"></a>

### `WebAudioDecodeJob` (struct)

One sound frame queued for the web host's decoder Worker.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `key` | `number` | `0` | — | — | — | Decode job key, returned with the decoded samples. |
| `frame` | `number` | `0` | — | — | — | Frame index in the sound. |
| `qoa` | `Uint8Array` | — | — | — | — | A one-frame QOA file. |

```rust
/// One sound frame queued for the web host's decoder Worker.
pub struct WebAudioDecodeJob {
    /// Decode job key, returned with the decoded samples.
    pub key: u32,
    /// Frame index in the sound.
    pub frame: u32,
    /// A one-frame QOA file.
    pub qoa: Uint8Array,
}
```

<sub>Module `game` line 666</sub>
