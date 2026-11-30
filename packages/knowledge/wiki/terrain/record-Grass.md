<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`terrain`](../terrain.md) · [index](../index.md)

<a id="record-Grass"></a>

### `og.Grass` (component)

A field of grass over a loaded terrain where one of its layers shows, generated on the GPU every frame out to `distance`: curved blades on a blue-noise pattern fixed to the terrain, growing where the layer's weight is, never over holes, in clumps sharing tint and height; thinning with distance, the terrain under and past them taking `farTint`. Bent by og.Wind. Visual only: nothing in the simulation reads it, and the same tick draws the same blades on every run. It grows over the og.Terrain drawing the same data (a visible one).

Token `og.Grass`, registered under the schema name `og.Grass`; its value type is `Grass`.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `data` | `TerrainData` | `0` | — | — | — | The terrain (og.terrain.load's TerrainInfo.data). |
| `layer` | `number` | `0` | ≤ 15 | — | — | The terrain layer that places it, 0 to 15. With a height blend it grows where the layer is drawn, the layers taken as standing level: a layer whose texture stands higher shows a little past that edge. |
| `density` | `number` | `300` | 0 … 4000 | — | tunable | Blades per square metre near the camera where the layer's weight is 1. |
| `distance` | `number` | `150` | 0 … 1000 | `m` | tunable | How far from the camera blades are drawn; they thin out to nothing there. |
| `farTint` | `boolean` | `true` | — | — | — | The terrain takes the field's average colour under its blades, where they thin out and past them, so the gaps and the far field read as the same grass. |
| `height` | `number` | `0.45` | 0 … 4 | `m` | tunable | The tallest blade. |
| `heightVariation` | `number` | `0.4` | 0 … 1 | `ratio` | tunable | How much shorter blades are than the tallest: 0 all alike, 1 down to nothing. |
| `width` | `number` | `0.012` | 0 … 0.5 | `m` | tunable | A blade's width at its root. |
| `curve` | `number` | `0.5` | 0 … 1 | `ratio` | tunable | How far blades droop along their length: 0 straight, 1 arching over. |
| `lean` | `number` | `0.3` | 0 … 1 | `ratio` | tunable | How far blades lean at rest, as a share of their height. |
| `clumpSize` | `number` | `1.2` | 0.05 … 20 | `m` | tunable | The size of the clumps blades grow in, sharing their tint and height. |
| `clumpLean` | `number` | `0.4` | 0 … 1 | `ratio` | tunable | How far blades lean out from their clump's centre, as a share of their height. |
| `tufts` | `number` | `0` | 0 … 1 | `ratio` | tunable | How far blades are pulled in towards their clump's centre: 0 an even lawn, 1 tight tufts. |
| `baseColor` | `Color` | `{ r: 0.04, g: 0.085, b: 0.024 }` | — | — | — | The roots' colour (linear). |
| `tipColor` | `Color` | `{ r: 0.235, g: 0.39, b: 0.11 }` | — | — | — | The tips' colour (linear). |
| `dryColor` | `Color` | `{ r: 0.45, g: 0.38, b: 0.17 }` | — | — | — | Dry grass's colour (linear): dry clumps and drying tips. |
| `colorVariation` | `number` | `0.3` | 0 … 1 | `ratio` | tunable | How much blades vary in brightness by clump, blade and patch. |
| `dryness` | `number` | `0.15` | 0 … 1 | `ratio` | tunable | The share of clumps that are dry, and how far tips dry. |
| `translucency` | `number` | `0.6` | 0 … 1 | `ratio` | tunable | How much sunlight passes through a blade lit from behind, tinted by it. |
| `sheen` | `number` | `0.4` | 0 … 1 | `ratio` | tunable | The upper blade's gloss: gusts show as a moving sheen. |
| `roughness` | `number` | `0.6` | 0.04 … 1 | — | tunable | The blade's roughness. |
| `sway` | `number` | `1` | 0 … 2 | — | tunable | How much og.Wind bends the blades: 1 as it blows, 0 still. |
| `stiffness` | `number` | `0.5` | 0 … 1 | `ratio` | tunable | How stiff the blades are: 0 bends furthest, 1 least, and sways faster. |
| `flutter` | `number` | `0.3` | 0 … 1 | `ratio` | tunable | How much the tips of near blades shiver in the wind. |
| `castShadows` | `boolean` | `true` | — | — | — | Whether the blades cast the sun's shadows (near the camera, into the first two cascades). Either way a blade is shaded by the field's own canopy between it and the sun, darker towards the roots the denser the field and the lower the sun. |
| `seed` | `number` | `1` | — | — | — | Another seed places the blades elsewhere. |
| `recovery` | `number` | `4` | 0 … 120 | `s` | tunable | How long blades pressed by an og.GrassPusher take to stand again after it leaves. |
| `types` | `readonly Entity[]` | `[]` | — | — | a list of at most 3 `Entity` (`List.Entity.3`): reads a frozen copy, writes a whole array | Up to three more kinds of blade among its own: entities carrying an og.GrassType (the field's own fields are its first kind). Each clump grows one kind, by `typeMap` or else the kinds' `share`; 0s and entities without an og.GrassType are skipped. |
| `typeMap` | `Texture` | `0` | — | — | — | Where each of `types` grows, over the terrain's extent (its top row along the terrain's -z edge, as the control map; loaded linear): red, green and blue the share of the first, second and third of `types` at each point, the rest the field's own kind. 0: every kind everywhere, by its share. |
| `densityMap` | `Texture` | `0` | — | — | — | Multiplies the blades' density over the terrain's extent (its red channel, laid out as typeMap; loaded linear): black grows none, a path through the meadow. 0: none. |
| `heightMap` | `Texture` | `0` | — | — | — | Multiplies the blades' height over the terrain's extent (its red channel, laid out as typeMap; loaded linear): short grass by a path, tall in the hollows. 0: none. |
| `avoidWater` | `number` | `0` | 0 … 100 | `m` | tunable | Grows no blade whose ground stands less than this above an og.Water surface over it (planar waters, endless seas, rivers and lakes), nor under it: grass stops short of the waterline. 0: anywhere. |

```rust
/// A field of grass over a loaded terrain where one of its layers shows, generated on the GPU every frame out to `distance`: curved blades on a blue-noise pattern fixed to the terrain, growing where the layer's weight is, never over holes, in clumps sharing tint and height; thinning with distance, the terrain under and past them taking `farTint`. Bent by og.Wind. Visual only: nothing in the simulation reads it, and the same tick draws the same blades on every run. It grows over the og.Terrain drawing the same data (a visible one).
#[og::component]
pub struct Grass {
    /// The terrain (og.terrain.load's TerrainInfo.data).
    pub data: TerrainData,
    /// The terrain layer that places it, 0 to 15. With a height blend it grows where the layer is drawn, the layers taken as standing level: a layer whose texture stands higher shows a little past that edge.
    #[og::max(15)]
    pub layer: u32,
    /// Blades per square metre near the camera where the layer's weight is 1.
    #[og::default(300)]
    #[og::min(0)]
    #[og::max(4000)]
    #[og::tunable]
    pub density: f32,
    /// How far from the camera blades are drawn; they thin out to nothing there.
    #[og::default(150)]
    #[og::min(0)]
    #[og::max(1000)]
    #[og::unit(m)]
    #[og::tunable]
    pub distance: f32,
    /// The terrain takes the field's average colour under its blades, where they thin out and past them, so the gaps and the far field read as the same grass.
    #[og::default(true)]
    pub farTint: bool,
    /// The tallest blade.
    #[og::default(0.45)]
    #[og::min(0)]
    #[og::max(4)]
    #[og::unit(m)]
    #[og::tunable]
    pub height: f32,
    /// How much shorter blades are than the tallest: 0 all alike, 1 down to nothing.
    #[og::default(0.4)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    #[og::tunable]
    pub heightVariation: f32,
    /// A blade's width at its root.
    #[og::default(0.012)]
    #[og::min(0)]
    #[og::max(0.5)]
    #[og::unit(m)]
    #[og::tunable]
    pub width: f32,
    /// How far blades droop along their length: 0 straight, 1 arching over.
    #[og::default(0.5)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    #[og::tunable]
    pub curve: f32,
    /// How far blades lean at rest, as a share of their height.
    #[og::default(0.3)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    #[og::tunable]
    pub lean: f32,
    /// The size of the clumps blades grow in, sharing their tint and height.
    #[og::default(1.2)]
    #[og::min(0.05)]
    #[og::max(20)]
    #[og::unit(m)]
    #[og::tunable]
    pub clumpSize: f32,
    /// How far blades lean out from their clump's centre, as a share of their height.
    #[og::default(0.4)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    #[og::tunable]
    pub clumpLean: f32,
    /// How far blades are pulled in towards their clump's centre: 0 an even lawn, 1 tight tufts.
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    #[og::tunable]
    pub tufts: f32,
    /// The roots' colour (linear).
    #[og::default(0.04, 0.085, 0.024)]
    pub baseColor: Color,
    /// The tips' colour (linear).
    #[og::default(0.235, 0.39, 0.11)]
    pub tipColor: Color,
    /// Dry grass's colour (linear): dry clumps and drying tips.
    #[og::default(0.45, 0.38, 0.17)]
    pub dryColor: Color,
    /// How much blades vary in brightness by clump, blade and patch.
    #[og::default(0.3)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    #[og::tunable]
    pub colorVariation: f32,
    /// The share of clumps that are dry, and how far tips dry.
    #[og::default(0.15)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    #[og::tunable]
    pub dryness: f32,
    /// How much sunlight passes through a blade lit from behind, tinted by it.
    #[og::default(0.6)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    #[og::tunable]
    pub translucency: f32,
    /// The upper blade's gloss: gusts show as a moving sheen.
    #[og::default(0.4)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    #[og::tunable]
    pub sheen: f32,
    /// The blade's roughness.
    #[og::default(0.6)]
    #[og::min(0.04)]
    #[og::max(1)]
    #[og::tunable]
    pub roughness: f32,
    /// How much og.Wind bends the blades: 1 as it blows, 0 still.
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(2)]
    #[og::tunable]
    pub sway: f32,
    /// How stiff the blades are: 0 bends furthest, 1 least, and sways faster.
    #[og::default(0.5)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    #[og::tunable]
    pub stiffness: f32,
    /// How much the tips of near blades shiver in the wind.
    #[og::default(0.3)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    #[og::tunable]
    pub flutter: f32,
    /// Whether the blades cast the sun's shadows (near the camera, into the first two cascades). Either way a blade is shaded by the field's own canopy between it and the sun, darker towards the roots the denser the field and the lower the sun.
    #[og::default(true)]
    pub castShadows: bool,
    /// Another seed places the blades elsewhere.
    #[og::default(1)]
    pub seed: u32,
    /// How long blades pressed by an og.GrassPusher take to stand again after it leaves.
    #[og::default(4)]
    #[og::min(0)]
    #[og::max(120)]
    #[og::unit(s)]
    #[og::tunable]
    pub recovery: f32,
    /// Up to three more kinds of blade among its own: entities carrying an og.GrassType (the field's own fields are its first kind). Each clump grows one kind, by `typeMap` or else the kinds' `share`; 0s and entities without an og.GrassType are skipped.
    pub types: List<Entity, 3>,
    /// Where each of `types` grows, over the terrain's extent (its top row along the terrain's -z edge, as the control map; loaded linear): red, green and blue the share of the first, second and third of `types` at each point, the rest the field's own kind. 0: every kind everywhere, by its share.
    pub typeMap: Texture,
    /// Multiplies the blades' density over the terrain's extent (its red channel, laid out as typeMap; loaded linear): black grows none, a path through the meadow. 0: none.
    pub densityMap: Texture,
    /// Multiplies the blades' height over the terrain's extent (its red channel, laid out as typeMap; loaded linear): short grass by a path, tall in the hollows. 0: none.
    pub heightMap: Texture,
    /// Grows no blade whose ground stands less than this above an og.Water surface over it (planar waters, endless seas, rivers and lakes), nor under it: grass stops short of the waterline. 0: anywhere.
    #[og::min(0)]
    #[og::max(100)]
    #[og::unit(m)]
    #[og::tunable]
    pub avoidWater: f32,
}
```

<sub>Module `terrain` line 267</sub>
