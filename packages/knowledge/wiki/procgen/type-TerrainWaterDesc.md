<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`procgen`](../procgen.md) · [index](../index.md)

<a id="type-TerrainWaterDesc"></a>

### `TerrainWaterDesc` (desc struct)

The terrain's water on the heights as they stand, routed on the drainage erosion and flow use: lakes where the ground holds water (each draining through its outlet), rivers down the drainage from where enough ground drains to them, falls where the water leaves a ledge, their channels carved with banks and a low levee beside the water, and each sample's distance to water for the biome rules. The cooked terrain carries the rivers and lakes; an og.Water whose `terrain` is the og.Terrain's entity draws them and floats bodies on them.

A desc: every field may be omitted and takes its default; `{}` is valid.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `source` | `number` | `20000` | 0.001 … 1000000000000 | `m2` | — | The ground draining to a point before a river starts there. |
| `width` | `number` | `2.5` | 0.001 … 10000 | `m` | — | A river's width at its source; it widens as the square root of the ground draining to it (Leopold & Maddock 1953). |
| `maxWidth` | `number` | `40` | 0.001 … 10000 | `m` | — | The widest a river grows (at least width). |
| `depth` | `number` | `0.5` | 0.001 … 1000 | `m` | — | A river's depth at its source; it deepens as the ground draining to it to the power 0.4. |
| `maxDepth` | `number` | `4` | 0.001 … 1000 | `m` | — | The deepest a river grows (at least depth). |
| `bank` | `number` | `3` | 0 … 10000 | `m` | — | The bank's run from the water's edge up to the ground at a river's source, growing with its width; a river cut deep gets a longer bank, never steeper than about 35 degrees. |
| `freeboard` | `number` | `0.35` | 0 … 1000 | `m` | — | How far the water stands below the lower ground across the river. |
| `roughness` | `number` | `0.035` | 0.001 … 1 | — | — | Manning's roughness of the channel (s/m^1/3; 0.03 a clean natural channel, 0.05 a weedy, stony one); steep reaches roughen by Jarrett's law. The current follows from it. |
| `minLength` | `number` | `40` | 0 … 10000000 | `m` | — | Headwater streams shorter than this are left out. |
| `lakeDepth` | `number` | `1` | 0 … 10000 | `m` | — | The shallowest basin kept as a lake, at its deepest; shallower ones the rivers cut through. |
| `lakeArea` | `number` | `600` | 0 … 1000000000000 | `m2` | — | The smallest basin kept as a lake. |
| `rock` | `number \| null` | `null` | — | — | — | The terrain layer (0 to 15) of the bedrock under its rivers' steps and falls: a line of fractured keystones across each step-pool's riser, some breaking the surface, and a ledge under each fall's lip that the jet leaves, drawn as cliff faces are. Absent: none. |

```rust
/// The terrain's water on the heights as they stand, routed on the drainage erosion and flow use: lakes where the ground holds water (each draining through its outlet), rivers down the drainage from where enough ground drains to them, falls where the water leaves a ledge, their channels carved with banks and a low levee beside the water, and each sample's distance to water for the biome rules. The cooked terrain carries the rivers and lakes; an og.Water whose `terrain` is the og.Terrain's entity draws them and floats bodies on them.
#[og::desc]
pub struct TerrainWaterDesc {
    /// The ground draining to a point before a river starts there.
    #[og::default(20000)]
    #[og::min(0.001)]
    #[og::max(1000000000000)]
    #[og::unit(m2)]
    pub source: f32,
    /// A river's width at its source; it widens as the square root of the ground draining to it (Leopold & Maddock 1953).
    #[og::default(2.5)]
    #[og::min(0.001)]
    #[og::max(10000)]
    #[og::unit(m)]
    pub width: f32,
    /// The widest a river grows (at least width).
    #[og::default(40)]
    #[og::min(0.001)]
    #[og::max(10000)]
    #[og::unit(m)]
    pub maxWidth: f32,
    /// A river's depth at its source; it deepens as the ground draining to it to the power 0.4.
    #[og::default(0.5)]
    #[og::min(0.001)]
    #[og::max(1000)]
    #[og::unit(m)]
    pub depth: f32,
    /// The deepest a river grows (at least depth).
    #[og::default(4)]
    #[og::min(0.001)]
    #[og::max(1000)]
    #[og::unit(m)]
    pub maxDepth: f32,
    /// The bank's run from the water's edge up to the ground at a river's source, growing with its width; a river cut deep gets a longer bank, never steeper than about 35 degrees.
    #[og::default(3)]
    #[og::min(0)]
    #[og::max(10000)]
    #[og::unit(m)]
    pub bank: f32,
    /// How far the water stands below the lower ground across the river.
    #[og::default(0.35)]
    #[og::min(0)]
    #[og::max(1000)]
    #[og::unit(m)]
    pub freeboard: f32,
    /// Manning's roughness of the channel (s/m^1/3; 0.03 a clean natural channel, 0.05 a weedy, stony one); steep reaches roughen by Jarrett's law. The current follows from it.
    #[og::default(0.035)]
    #[og::min(0.001)]
    #[og::max(1)]
    pub roughness: f32,
    /// Headwater streams shorter than this are left out.
    #[og::default(40)]
    #[og::min(0)]
    #[og::max(10000000)]
    #[og::unit(m)]
    pub minLength: f32,
    /// The shallowest basin kept as a lake, at its deepest; shallower ones the rivers cut through.
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(10000)]
    #[og::unit(m)]
    pub lakeDepth: f32,
    /// The smallest basin kept as a lake.
    #[og::default(600)]
    #[og::min(0)]
    #[og::max(1000000000000)]
    #[og::unit(m2)]
    pub lakeArea: f32,
    /// The terrain layer (0 to 15) of the bedrock under its rivers' steps and falls: a line of fractured keystones across each step-pool's riser, some breaking the surface, and a ledge under each fall's lip that the jet leaves, drawn as cliff faces are. Absent: none.
    pub rock: Option<u32>,
}
```

<sub>Module `procgen` line 1017</sub>
