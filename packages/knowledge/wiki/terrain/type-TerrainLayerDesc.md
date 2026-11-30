<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`terrain`](../terrain.md) · [index](../index.md)

<a id="type-TerrainLayerDesc"></a>

### `TerrainLayerDesc` (desc struct)

One material layer of a terrain: its look and the rules that place it. A layer shows where its control-map channel (1 without a map) times its slope band times its altitude band is high; the layers' weights are normalised.

A desc: every field may be omitted and takes its default; `{}` is valid.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `color` | `Color` | `{ r: 1, g: 1, b: 1 }` | — | — | — | Multiplies the layer's texture (linear). |
| `roughness` | `number` | `0.9` | 0.04 … 1 | — | — | Its roughness. |
| `tile` | `number` | `4` | 0.01 … 1000 | `m` | — | Metres per repeat of its textures. |
| `triplanar` | `boolean` | `false` | — | — | — | Sample by three projections blended by the normal. Otherwise the layer takes the two projections facing the surface most (biplanar): from above alone up to about 35°, the side one fading in on steeper ground, so a steep face never streaks. |
| `antiTiling` | `number` | `0.7` | 0 … 1 | `ratio` | — | How far the texture's repeat is broken: each point blends three hexagonal tiles of it, each turned (by up to half a turn at 1) and moved by its own hash, so no period shows across a field. 0: the plain repeat (one read, not three). On by default: a repeat shows on any ground across a slope. |
| `heightContrast` | `number` | `0` | 0 … 1 | `ratio` | — | How sharp the height blend (the terrain file's `heightBlend`) is at this layer's edges: 0 the default window, 1 ten times narrower (a crisp rim). |
| `cover` | `number` | `0` | 0 … 1 | `ratio` | — | How far the layer (snow, sand, silt, water) settles into the hollows of the layers it blends with: in the height blend its height becomes theirs inverted, so partial cover fills their low points first and its edge thins out. 0: its own height map; 1: theirs inverted. |
| `macroVariation` | `number` | `0.35` | 0 … 1 | `ratio` | — | A slow drift over the ground, over 16 to 120 of its repeats, so a field of one layer does not read as one tint: its brightness moves by up to 30 % either way, and its patches lean towards `macroColor` by as much. 0: none. On by default, for the same reason as antiTiling. |
| `macroColor` | `Color` | `{ r: 1, g: 1, b: 1 }` | — | — | — | What the macro drift's patches multiply the layer's colour by (linear), at full drift: such as a drier, yellower grass among green. White: brightness alone. |
| `far` | `number` | `0` | 0 … 64 | — | — | With distance its albedo is read again this many times coarser and half blended in (a distance blend), so a field of it far off keeps a pattern instead of its maps' mean colour. 0 or 1: none. |
| `farDistance` | `number` | `0` | 0 … 100000 | `m` | — | Metres from the camera where the coarse read (`far`) has blended in, starting from half of that. 0: 40 of its repeats. |
| `displacement` | `number` | `0` | 0 … 4 | `m` | — | Metres the drawn ground moves along its normal by the layer's height map (its albedo's alpha, about its middle) within og.Terrain's `displacementDistance`, where the layer shows, cliffs included. Only drawn: collision, og.terrain.sample and picking keep the height field. 0: flat. |
| `cellVariation` | `number` | `0` | 0 … 1 | `ratio` | — | How much each cell of the layer's pattern takes its own tone: its normal map's alpha names the cell (0 to 1; opaque for none), and at 1 each cell's brightness and warmth move by up to 25 % and 20 %. 0: none. |
| `normalStrength` | `number` | `1` | 0 … 4 | — | — | How strongly its normal map bends the surface. |
| `detail` | `number` | `0` | 0 … 64 | — | — | Close to the camera its normal map is read again this many times finer and the two reads' slopes added, so the ground keeps grain where one repeat spans metres (a detail normal; its mips flatten it with distance, and it is not read past 64 of its repeats). 0 or 1: none. |
| `detailStrength` | `number` | `0` | 0 … 4 | — | — | How strongly the detail read bends the surface. 0: not read. |
| `surfaceOnly` | `boolean` | `false` | — | — | — | Shown only on the ground and what stands above it: never on an og.TerrainStamp's faces under the ground's surface (a cave's floor and walls take the other layers by their own rules). |
| `slopeMin` | `number` | `0` | 0 … 90 | `deg` | — | The flattest slope it shows on. |
| `slopeMax` | `number` | `90` | 0 … 90 | `deg` | — | The steepest. |
| `slopeFade` | `number` | `4` | 0 … 90 | `deg` | — | How far past its slopes it fades out. |
| `altitudeMin` | `number` | `-1000000` | — | `m` | — | The lowest height above the terrain's origin it shows at. |
| `altitudeMax` | `number` | `1000000` | — | `m` | — | The highest. |
| `altitudeFade` | `number` | `4` | ≥ 0 | `m` | — | How far past its heights it fades out. |

```rust
/// One material layer of a terrain: its look and the rules that place it. A layer shows where its control-map channel (1 without a map) times its slope band times its altitude band is high; the layers' weights are normalised.
#[og::desc]
pub struct TerrainLayerDesc {
    /// Multiplies the layer's texture (linear).
    #[og::default(1, 1, 1)]
    pub color: Color,
    /// Its roughness.
    #[og::default(0.9)]
    #[og::min(0.04)]
    #[og::max(1)]
    pub roughness: f32,
    /// Metres per repeat of its textures.
    #[og::default(4)]
    #[og::min(0.01)]
    #[og::max(1000)]
    #[og::unit(m)]
    pub tile: f32,
    /// Sample by three projections blended by the normal. Otherwise the layer takes the two projections facing the surface most (biplanar): from above alone up to about 35°, the side one fading in on steeper ground, so a steep face never streaks.
    pub triplanar: bool,
    /// How far the texture's repeat is broken: each point blends three hexagonal tiles of it, each turned (by up to half a turn at 1) and moved by its own hash, so no period shows across a field. 0: the plain repeat (one read, not three). On by default: a repeat shows on any ground across a slope.
    #[og::default(0.7)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub antiTiling: f32,
    /// How sharp the height blend (the terrain file's `heightBlend`) is at this layer's edges: 0 the default window, 1 ten times narrower (a crisp rim).
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub heightContrast: f32,
    /// How far the layer (snow, sand, silt, water) settles into the hollows of the layers it blends with: in the height blend its height becomes theirs inverted, so partial cover fills their low points first and its edge thins out. 0: its own height map; 1: theirs inverted.
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub cover: f32,
    /// A slow drift over the ground, over 16 to 120 of its repeats, so a field of one layer does not read as one tint: its brightness moves by up to 30 % either way, and its patches lean towards `macroColor` by as much. 0: none. On by default, for the same reason as antiTiling.
    #[og::default(0.35)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub macroVariation: f32,
    /// What the macro drift's patches multiply the layer's colour by (linear), at full drift: such as a drier, yellower grass among green. White: brightness alone.
    #[og::default(1, 1, 1)]
    pub macroColor: Color,
    /// With distance its albedo is read again this many times coarser and half blended in (a distance blend), so a field of it far off keeps a pattern instead of its maps' mean colour. 0 or 1: none.
    #[og::min(0)]
    #[og::max(64)]
    pub far: f32,
    /// Metres from the camera where the coarse read (`far`) has blended in, starting from half of that. 0: 40 of its repeats.
    #[og::min(0)]
    #[og::max(100000)]
    #[og::unit(m)]
    pub farDistance: f32,
    /// Metres the drawn ground moves along its normal by the layer's height map (its albedo's alpha, about its middle) within og.Terrain's `displacementDistance`, where the layer shows, cliffs included. Only drawn: collision, og.terrain.sample and picking keep the height field. 0: flat.
    #[og::min(0)]
    #[og::max(4)]
    #[og::unit(m)]
    pub displacement: f32,
    /// How much each cell of the layer's pattern takes its own tone: its normal map's alpha names the cell (0 to 1; opaque for none), and at 1 each cell's brightness and warmth move by up to 25 % and 20 %. 0: none.
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub cellVariation: f32,
    /// How strongly its normal map bends the surface.
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(4)]
    pub normalStrength: f32,
    /// Close to the camera its normal map is read again this many times finer and the two reads' slopes added, so the ground keeps grain where one repeat spans metres (a detail normal; its mips flatten it with distance, and it is not read past 64 of its repeats). 0 or 1: none.
    #[og::min(0)]
    #[og::max(64)]
    pub detail: f32,
    /// How strongly the detail read bends the surface. 0: not read.
    #[og::min(0)]
    #[og::max(4)]
    pub detailStrength: f32,
    /// Shown only on the ground and what stands above it: never on an og.TerrainStamp's faces under the ground's surface (a cave's floor and walls take the other layers by their own rules).
    pub surfaceOnly: bool,
    /// The flattest slope it shows on.
    #[og::min(0)]
    #[og::max(90)]
    #[og::unit(deg)]
    pub slopeMin: f32,
    /// The steepest.
    #[og::default(90)]
    #[og::min(0)]
    #[og::max(90)]
    #[og::unit(deg)]
    pub slopeMax: f32,
    /// How far past its slopes it fades out.
    #[og::default(4)]
    #[og::min(0)]
    #[og::max(90)]
    #[og::unit(deg)]
    pub slopeFade: f32,
    /// The lowest height above the terrain's origin it shows at.
    #[og::default(-1000000)]
    #[og::unit(m)]
    pub altitudeMin: f32,
    /// The highest.
    #[og::default(1000000)]
    #[og::unit(m)]
    pub altitudeMax: f32,
    /// How far past its heights it fades out.
    #[og::default(4)]
    #[og::min(0)]
    #[og::unit(m)]
    pub altitudeFade: f32,
}
```

<sub>Module `terrain` line 683</sub>
