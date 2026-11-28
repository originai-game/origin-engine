<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`procgen`](../procgen.md) · [index](../index.md)

<a id="type-FbmDesc"></a>

### `FbmDesc` (desc struct)

Fractal noise (FBM): `octaves` layers, each `lacunarity` times the frequency and `gain` times the amplitude of the last, divided by the amplitudes' sum, so the value stays about -1 to 1. Optional domain warping displaces coordinates before sampling.

A desc: every field may be omitted and takes its default; `{}` is valid.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `seed` | `number` | `0` | — | — | — | The stream's seed: `world.resource(og.Rng)`'s value `.fork("terrain").seed`. Each octave hashes independently from it. |
| `kind` | `NoiseKind` | `"perlin"` | — | — | — | Noise basis or fractal shaping. |
| `octaves` | `number` | `1` | 1 … 16 | — | — | Layers summed. |
| `frequency` | `number` | `1` | ≥ 0 | — | — | The first octave's frequency: features about 1 / frequency apart. |
| `lacunarity` | `number` | `2` | ≥ 1 | — | — | Each octave's frequency over the last's. |
| `gain` | `number` | `0.5` | 0 … 1 | — | — | Each octave's amplitude over the last's (persistence). |
| `threeD` | `boolean` | `false` | — | — | — | Sample 3D noise at z (a slice that changes smoothly with z: animate it by moving z); 2D ignores z. |
| `warp` | `number` | `0` | ≥ 0 | — | — | Domain warp displacement amplitude (0: no warp). |
| `warpFrequency` | `number` | `1` | ≥ 0 | — | — | Domain warp frequency multiplier. |
| `warpOctaves` | `number` | `2` | 1 … 8 | — | — | Octaves in the domain warp field. |

```rust
/// Fractal noise (FBM): `octaves` layers, each `lacunarity` times the frequency and `gain` times the amplitude of the last, divided by the amplitudes' sum, so the value stays about -1 to 1. Optional domain warping displaces coordinates before sampling.
#[og::desc]
pub struct FbmDesc {
    /// The stream's seed: `world.resource(og.Rng)`'s value `.fork("terrain").seed`. Each octave hashes independently from it.
    pub seed: u32,
    /// Noise basis or fractal shaping.
    pub kind: NoiseKind,
    /// Layers summed.
    #[og::default(1)]
    #[og::min(1)]
    #[og::max(16)]
    pub octaves: u32,
    /// The first octave's frequency: features about 1 / frequency apart.
    #[og::default(1)]
    #[og::min(0)]
    pub frequency: f32,
    /// Each octave's frequency over the last's.
    #[og::default(2)]
    #[og::min(1)]
    pub lacunarity: f32,
    /// Each octave's amplitude over the last's (persistence).
    #[og::default(0.5)]
    #[og::min(0)]
    #[og::max(1)]
    pub gain: f32,
    /// Sample 3D noise at z (a slice that changes smoothly with z: animate it by moving z); 2D ignores z.
    pub threeD: bool,
    /// Domain warp displacement amplitude (0: no warp).
    #[og::min(0)]
    pub warp: f32,
    /// Domain warp frequency multiplier.
    #[og::default(1)]
    #[og::min(0)]
    pub warpFrequency: f32,
    /// Octaves in the domain warp field.
    #[og::default(2)]
    #[og::min(1)]
    #[og::max(8)]
    pub warpOctaves: u32,
}
```

<sub>Module `procgen` line 21</sub>
