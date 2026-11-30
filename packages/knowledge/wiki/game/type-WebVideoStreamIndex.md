<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`game`](../game.md) · [index](../index.md)

<a id="type-WebVideoStreamIndex"></a>

### `WebVideoStreamIndex` (struct)

A streamed video's index handed to the web host's decoder once.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `key` | `number` | `0` | — | — | — | Stream key used by subsequent chunk and frame calls. |
| `width` | `number` | `0` | — | — | — | Frame width in texels. |
| `height` | `number` | `0` | — | — | — | Frame height in texels. |
| `codec` | `string` | `""` | — | — | — | WebCodecs codec string; empty for AV1. |
| `config` | `Uint8Array` | — | — | — | — | Codec configuration record; empty for AV1. |
| `table` | `Uint32Array` | — | — | — | — | Each frame's offset in its chunk, byte size and key-frame flag. |
| `chunkFrames` | `number` | `0` | — | — | — | Frames per chunk. |

```rust
/// A streamed video's index handed to the web host's decoder once.
pub struct WebVideoStreamIndex {
    /// Stream key used by subsequent chunk and frame calls.
    pub key: f64,
    /// Frame width in texels.
    pub width: u32,
    /// Frame height in texels.
    pub height: u32,
    /// WebCodecs codec string; empty for AV1.
    pub codec: String,
    /// Codec configuration record; empty for AV1.
    pub config: Uint8Array,
    /// Each frame's offset in its chunk, byte size and key-frame flag.
    pub table: Uint32Array,
    /// Frames per chunk.
    pub chunkFrames: u32,
}
```

<sub>Module `game` line 671</sub>
