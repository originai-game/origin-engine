<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`procgen`](../procgen.md) · [index](../index.md)

<a id="type-HeightmapDesc"></a>

### `HeightmapDesc` (desc struct)

Deterministic procedural terrain heightmap, erosion, rivers and biome control map generator (matching `og cook`'s terrain generator bit for bit).

A desc: every field may be omitted and takes its default; `{}` is valid.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `size` | `Vector2` | `{ x: 256, y: 256 }` | — | `m` | — | World extent along x and z. |
| `columns` | `number` | `257` | 2 … 4097 | — | — | Samples along x. |
| `rows` | `number` | `257` | 2 … 4097 | — | — | Samples along z. |
| `heights` | `Float32Array \| null` | `null` | — | — | — | Optional row-major metres (columns × rows). Skips noise/mask and applies cook's erosion, thermal, terraces, shore, rivers and biomes without normalising/clipping. Input terraces anchor at zero. |
| `channels` | `readonly TerrainChannelDesc[]` | `[]` | — | — | — | Explicit valley/river polylines; no inferred branches. Intersections take the lower carved bed. |
| `preserve` | `Float32Array \| null` | `null` | — | — | — | Optional columns × rows weights in 0..1. After all carving, blend toward the original base: 0 free, 1 bit-exact original. This is a final shape constraint, not an impermeable erosion boundary. |
| `preserveBorder` | `number` | `0` | ≤ 4097 | — | — | Width in samples of the boundary pinned to the original base, overriding preserve weights. A band covering the whole field pins every sample. |
| `minHeight` | `number` | `0` | — | `m` | — | Lowest base height before erosion. |
| `maxHeight` | `number` | `48` | — | `m` | — | Highest base height before erosion. |
| `seed` | `number` | `1` | — | — | — | Deterministic seed. |
| `octaves` | `number` | `6` | 1 … 12 | — | — | Fractal noise octaves. |
| `frequency` | `number` | `3` | 0.001 … 10000 | — | — | Base noise periods across the terrain. |
| `lacunarity` | `number` | `2` | 1 … 8 | — | — | Frequency multiplier per octave. |
| `gain` | `number` | `0.5` | 0 … 1 | — | — | Amplitude multiplier per octave. |
| `warp` | `number` | `0` | 0 … 100 | — | — | Domain warp strength (0: none). |
| `mask` | `HeightmapMask` | `"none"` | — | — | — | Macro terrain shaping mask. |
| `maskStrength` | `number` | `0.4` | 0 … 1 | — | — | Island coast falloff width (0..1) or ridge blend factor (0..1). |
| `erosion` | `HydraulicErosionDesc \| null` | `null` | — | — | — | Optional hydraulic droplet erosion pass. |
| `thermal` | `ThermalErosionDesc \| null` | `null` | — | — | — | Optional thermal talus erosion pass. |
| `terraceStep` | `number` | `0` | 0 … 1000000 | `m` | — | Terrace step height in metres (0: disabled). |
| `terraceBlend` | `number` | `0.4` | 0 … 1 | — | — | Smooth fraction of a terrace step, matching terrain.generate.terraces.blend. |
| `seaLevel` | `number \| null` | `null` | — | `m` | — | Optional sea level height for coastal shore flattening and river outlets. |
| `shore` | `number` | `2` | 0 … 1000000 | `m` | — | Shore flattening margin above sea level. |
| `rivers` | `RiverCarveDesc \| null` | `null` | — | — | — | Optional drainage river carving pass. |
| `moisture` | `MoistureDesc` | `{}` | — | — | — | Moisture settings for biome painting. |
| `biomes` | `readonly BiomeRuleDesc[]` | `[]` | — | — | — | Biome control-map rules (empty omits the control map). |

```rust
/// Deterministic procedural terrain heightmap, erosion, rivers and biome control map generator (matching `og cook`'s terrain generator bit for bit).
#[og::desc]
pub struct HeightmapDesc {
    /// World extent along x and z.
    #[og::default(256, 256)]
    #[og::unit(m)]
    pub size: Vector2,
    /// Samples along x.
    #[og::default(257)]
    #[og::min(2)]
    #[og::max(4097)]
    pub columns: u32,
    /// Samples along z.
    #[og::default(257)]
    #[og::min(2)]
    #[og::max(4097)]
    pub rows: u32,
    /// Optional row-major metres (columns × rows). Skips noise/mask and applies cook's erosion, thermal, terraces, shore, rivers and biomes without normalising/clipping. Input terraces anchor at zero.
    pub heights: Option<Float32Array>,
    /// Explicit valley/river polylines; no inferred branches. Intersections take the lower carved bed.
    pub channels: List<TerrainChannelDesc>,
    /// Optional columns × rows weights in 0..1. After all carving, blend toward the original base: 0 free, 1 bit-exact original. This is a final shape constraint, not an impermeable erosion boundary.
    pub preserve: Option<Float32Array>,
    /// Width in samples of the boundary pinned to the original base, overriding preserve weights. A band covering the whole field pins every sample.
    #[og::max(4097)]
    pub preserveBorder: u32,
    /// Lowest base height before erosion.
    #[og::default(0)]
    #[og::unit(m)]
    pub minHeight: f32,
    /// Highest base height before erosion.
    #[og::default(48)]
    #[og::unit(m)]
    pub maxHeight: f32,
    /// Deterministic seed.
    #[og::default(1)]
    pub seed: u32,
    /// Fractal noise octaves.
    #[og::default(6)]
    #[og::min(1)]
    #[og::max(12)]
    pub octaves: u32,
    /// Base noise periods across the terrain.
    #[og::default(3)]
    #[og::min(0.001)]
    #[og::max(10000)]
    pub frequency: f32,
    /// Frequency multiplier per octave.
    #[og::default(2)]
    #[og::min(1)]
    #[og::max(8)]
    pub lacunarity: f32,
    /// Amplitude multiplier per octave.
    #[og::default(0.5)]
    #[og::min(0)]
    #[og::max(1)]
    pub gain: f32,
    /// Domain warp strength (0: none).
    #[og::min(0)]
    #[og::max(100)]
    pub warp: f32,
    /// Macro terrain shaping mask.
    pub mask: HeightmapMask,
    /// Island coast falloff width (0..1) or ridge blend factor (0..1).
    #[og::default(0.4)]
    #[og::min(0)]
    #[og::max(1)]
    pub maskStrength: f32,
    /// Optional hydraulic droplet erosion pass.
    pub erosion: Option<HydraulicErosionDesc>,
    /// Optional thermal talus erosion pass.
    pub thermal: Option<ThermalErosionDesc>,
    /// Terrace step height in metres (0: disabled).
    #[og::min(0)]
    #[og::max(1000000)]
    #[og::unit(m)]
    pub terraceStep: f32,
    /// Smooth fraction of a terrace step, matching terrain.generate.terraces.blend.
    #[og::default(0.4)]
    #[og::min(0)]
    #[og::max(1)]
    pub terraceBlend: f32,
    /// Optional sea level height for coastal shore flattening and river outlets.
    #[og::unit(m)]
    pub seaLevel: Option<f32>,
    /// Shore flattening margin above sea level.
    #[og::default(2)]
    #[og::min(0)]
    #[og::max(1000000)]
    #[og::unit(m)]
    pub shore: f32,
    /// Optional drainage river carving pass.
    pub rivers: Option<RiverCarveDesc>,
    /// Moisture settings for biome painting.
    pub moisture: MoistureDesc,
    /// Biome control-map rules (empty omits the control map).
    pub biomes: List<BiomeRuleDesc>,
}
```

<sub>Module `procgen` line 591</sub>
