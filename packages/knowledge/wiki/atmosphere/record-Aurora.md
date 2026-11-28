<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`atmosphere`](../atmosphere.md) · [index](../index.md)

<a id="record-Aurora"></a>

### `og.Aurora` (resource)

The aurora: curtains of light in the upper atmosphere raymarched in the procedural sky (after Lawlor and Genetti 2011), each a sheet of falling electrons along the auroral oval, folded by travelling waves and curled by a Kelvin-Helmholtz instability, glowing by height as the electrons' energy deposits (green oxygen near 114 km, a nitrogen border below, red oxygen above 200 km; Whiter et al. 2023). Emission only, under the clouds; invisible against a daylight sky. It follows the tick's clock. Drawn over the procedural sky. Visual only.

Token `og.Aurora`, registered under the schema name `og.Aurora`; its value type is `Aurora`.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `enabled` | `boolean` | `false` | — | — | — | Draw the aurora. |
| `intensity` | `number` | `1` | 0 … 20 | — | tunable | How bright the display is: 1 a bright display against a night sky, 0.3 a faint one. |
| `activity` | `number` | `0.4` | 0 … 1 | `ratio` | tunable | 0 quiet, smooth arcs; 0.5 folding, rayed curtains; 1 a substorm's breakup, curled and fragmented, moving fast. |
| `curtains` | `number` | `3` | 1 … 6 | — | — | How many arcs, one behind another. |
| `direction` | `number` | `180` | — | `deg` | tunable | The heading the arcs lie at from the world's origin: about +Y from +Z towards +X (as og.DayNight's azimuth), so 180 puts them towards -Z. |
| `distance` | `number` | `150000` | 0 … 1500000 | `m` | tunable | How far the first arc is from the world's origin over the ground (0: overhead). |
| `spread` | `number` | `70000` | ≥ 0 | `m` | tunable | The distance between successive arcs. |
| `energy` | `number` | `2` | 0.3 … 20 | — | tunable | The falling electrons' characteristic energy in keV: about 2 for a typical display; under 1 a high, red-topped aurora; over 5 a low one with a pink-violet lower border. |
| `speed` | `number` | `1` | 0 … 20 | — | tunable | How fast the folds travel and the rays drift (1: as observed). |
| `seed` | `number` | `0` | — | — | — | The display's seed: its curtains' shapes and their curls. |
| `greenColor` | `Color` | `{ r: 0.29, g: 1, b: 0 }` | — | — | — | The oxygen green line's colour (557.7 nm): by default its spectral colour, a yellow-green; a camera's photograph renders it bluer (0.1 1 0.55). |
| `redColor` | `Color` | `{ r: 1, g: 0, b: 0.06 }` | — | — | — | The oxygen red line's colour (630.0 nm), of the high tops. |
| `nitrogenColor` | `Color` | `{ r: 0.57, g: 0, b: 1 }` | — | — | — | The nitrogen bands' colour (427.8 nm and the red first positive band), of the lower border: violet to pink. |

```rust
/// The aurora: curtains of light in the upper atmosphere raymarched in the procedural sky (after Lawlor and Genetti 2011), each a sheet of falling electrons along the auroral oval, folded by travelling waves and curled by a Kelvin-Helmholtz instability, glowing by height as the electrons' energy deposits (green oxygen near 114 km, a nitrogen border below, red oxygen above 200 km; Whiter et al. 2023). Emission only, under the clouds; invisible against a daylight sky. It follows the tick's clock. Drawn over the procedural sky. Visual only.
#[og::resource]
pub struct Aurora {
    /// Draw the aurora.
    pub enabled: bool,
    /// How bright the display is: 1 a bright display against a night sky, 0.3 a faint one.
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(20)]
    #[og::tunable]
    pub intensity: f32,
    /// 0 quiet, smooth arcs; 0.5 folding, rayed curtains; 1 a substorm's breakup, curled and fragmented, moving fast.
    #[og::default(0.4)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    #[og::tunable]
    pub activity: f32,
    /// How many arcs, one behind another.
    #[og::default(3)]
    #[og::min(1)]
    #[og::max(6)]
    pub curtains: u32,
    /// The heading the arcs lie at from the world's origin: about +Y from +Z towards +X (as og.DayNight's azimuth), so 180 puts them towards -Z.
    #[og::default(180)]
    #[og::unit(deg)]
    #[og::tunable]
    pub direction: f32,
    /// How far the first arc is from the world's origin over the ground (0: overhead).
    #[og::default(150000)]
    #[og::min(0)]
    #[og::max(1500000)]
    #[og::unit(m)]
    #[og::tunable]
    pub distance: f32,
    /// The distance between successive arcs.
    #[og::default(70000)]
    #[og::min(0)]
    #[og::unit(m)]
    #[og::tunable]
    pub spread: f32,
    /// The falling electrons' characteristic energy in keV: about 2 for a typical display; under 1 a high, red-topped aurora; over 5 a low one with a pink-violet lower border.
    #[og::default(2)]
    #[og::min(0.3)]
    #[og::max(20)]
    #[og::tunable]
    pub energy: f32,
    /// How fast the folds travel and the rays drift (1: as observed).
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(20)]
    #[og::tunable]
    pub speed: f32,
    /// The display's seed: its curtains' shapes and their curls.
    pub seed: u32,
    /// The oxygen green line's colour (557.7 nm): by default its spectral colour, a yellow-green; a camera's photograph renders it bluer (0.1 1 0.55).
    #[og::default(0.29, 1, 0)]
    pub greenColor: Color,
    /// The oxygen red line's colour (630.0 nm), of the high tops.
    #[og::default(1, 0, 0.06)]
    pub redColor: Color,
    /// The nitrogen bands' colour (427.8 nm and the red first positive band), of the lower border: violet to pink.
    #[og::default(0.57, 0, 1)]
    pub nitrogenColor: Color,
}
```

<sub>Module `atmosphere` line 468</sub>
