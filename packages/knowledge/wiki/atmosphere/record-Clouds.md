<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`atmosphere`](../atmosphere.md) · [index](../index.md)

<a id="record-Clouds"></a>

### `og.Clouds` (resource)

Volumetric clouds of one kind (`kind`: cumulus by default) over any background, including an authored LDR or HDR Environment, plus thin high cirrus. The same curved-shell march works above, inside or below the deck: above top, see sunlit tops fading with distance. Lit by the DirectionalLight (aim from og.load.environmentSun for an authored sky) and the environment's SH ambient; procedural skies keep their clear-sky lighting. Wind drifts shapes deterministically. Cover dims scene lighting and the clouds cast shadows. Alone clouds bring the built-in sky. Visual only.

Token `og.Clouds`, registered under the schema name `og.Clouds`; its value type is `Clouds`.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `enabled` | `boolean` | `false` | — | — | — | Draw the clouds. |
| `kind` | `CloudKind` | `"cumulus"` | — | — | — | The kind of cloud in the volumetric layer. |
| `coverage` | `number` | `0.45` | 0 … 1 | `ratio` | tunable | How much of the sky the clouds cover: 0 none, 0.3 fair weather, 0.6 broken, 1 overcast. |
| `density` | `number` | `0.04` | 0 … 0.5 | — | tunable | How thick a cloud's body is per metre, reached some tens of metres inside its surface (0.04: cumulus; 0.01: thin and translucent; 0.08: dense storm cloud). |
| `base` | `number` | `1500` | — | `m` | tunable | The cloud base's world y, in metres; negative places it below the game's origin. With og.PhysicalSky, its altitude is the sea-level height of world y 0 for the clouds too. |
| `thickness` | `number` | `1800` | ≥ 0 | `m` | tunable | How tall the layer is (0: no cumulus, only the high layer). |
| `scale` | `number` | `9000` | 500 … 200000 | `m` | tunable | The size of the largest cloud shapes. |
| `wind` | `Vector3` | `{ x: 0, y: 0.4, z: 0 }` | — | `mps` | tunable | Their own motion, added to og.Wind's (which carries them twice as fast as it blows at the ground): x and z a drift, y how fast their shapes turn over. |
| `color` | `Color` | `{ r: 1, g: 1, b: 1 }` | — | — | — | Their albedo: white for fair-weather clouds, a grey for rain clouds. |
| `detail` | `number` | `0.35` | 0 … 1 | `ratio` | tunable | How deep fine noise erodes their surface (0: smooth lumps, 0.35: billows, 1: wispy). |
| `layer` | `number` | `0.3` | 0 … 1 | `ratio` | tunable | The high thin layer's cover (0: none). |
| `layerAltitude` | `number` | `8000` | ≥ 0 | `m` | tunable | The high layer's height (kept above the cumulus). |
| `shadows` | `number` | `1` | 0 … 1 | `ratio` | tunable | How dark the cumulus's shadows fall on the world, drifting with the clouds: 1 the shadows they cast, 0 none (the sun a little dimmer everywhere instead). They fall where the sun casts shadows, as dark as the cloud over them is thick, on a sun that dims as the cover closes into an overcast. |
| `steps` | `number` | `48` | 8 … 256 | — | — | Samples along each view ray through the cumulus: more is smoother and costs more. |
| `seed` | `number` | `1` | — | — | — | Seed for the procedural cloud weather map, 3D billows and detail noise: changing it generates a distinct deterministic sky layout. |

```rust
/// Volumetric clouds of one kind (`kind`: cumulus by default) over any background, including an authored LDR or HDR Environment, plus thin high cirrus. The same curved-shell march works above, inside or below the deck: above top, see sunlit tops fading with distance. Lit by the DirectionalLight (aim from og.load.environmentSun for an authored sky) and the environment's SH ambient; procedural skies keep their clear-sky lighting. Wind drifts shapes deterministically. Cover dims scene lighting and the clouds cast shadows. Alone clouds bring the built-in sky. Visual only.
#[og::resource]
pub struct Clouds {
    /// Draw the clouds.
    pub enabled: bool,
    /// The kind of cloud in the volumetric layer.
    pub kind: CloudKind,
    /// How much of the sky the clouds cover: 0 none, 0.3 fair weather, 0.6 broken, 1 overcast.
    #[og::default(0.45)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    #[og::tunable]
    pub coverage: f32,
    /// How thick a cloud's body is per metre, reached some tens of metres inside its surface (0.04: cumulus; 0.01: thin and translucent; 0.08: dense storm cloud).
    #[og::default(0.04)]
    #[og::min(0)]
    #[og::max(0.5)]
    #[og::tunable]
    pub density: f32,
    /// The cloud base's world y, in metres; negative places it below the game's origin. With og.PhysicalSky, its altitude is the sea-level height of world y 0 for the clouds too.
    #[og::default(1500)]
    #[og::unit(m)]
    #[og::tunable]
    pub base: f32,
    /// How tall the layer is (0: no cumulus, only the high layer).
    #[og::default(1800)]
    #[og::min(0)]
    #[og::unit(m)]
    #[og::tunable]
    pub thickness: f32,
    /// The size of the largest cloud shapes.
    #[og::default(9000)]
    #[og::min(500)]
    #[og::max(200000)]
    #[og::unit(m)]
    #[og::tunable]
    pub scale: f32,
    /// Their own motion, added to og.Wind's (which carries them twice as fast as it blows at the ground): x and z a drift, y how fast their shapes turn over.
    #[og::default(0, 0.4, 0)]
    #[og::unit(mps)]
    #[og::tunable]
    pub wind: Vector3,
    /// Their albedo: white for fair-weather clouds, a grey for rain clouds.
    #[og::default(1, 1, 1)]
    pub color: Color,
    /// How deep fine noise erodes their surface (0: smooth lumps, 0.35: billows, 1: wispy).
    #[og::default(0.35)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    #[og::tunable]
    pub detail: f32,
    /// The high thin layer's cover (0: none).
    #[og::default(0.3)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    #[og::tunable]
    pub layer: f32,
    /// The high layer's height (kept above the cumulus).
    #[og::default(8000)]
    #[og::min(0)]
    #[og::unit(m)]
    #[og::tunable]
    pub layerAltitude: f32,
    /// How dark the cumulus's shadows fall on the world, drifting with the clouds: 1 the shadows they cast, 0 none (the sun a little dimmer everywhere instead). They fall where the sun casts shadows, as dark as the cloud over them is thick, on a sun that dims as the cover closes into an overcast.
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    #[og::tunable]
    pub shadows: f32,
    /// Samples along each view ray through the cumulus: more is smoother and costs more.
    #[og::default(48)]
    #[og::min(8)]
    #[og::max(256)]
    pub steps: u32,
    /// Seed for the procedural cloud weather map, 3D billows and detail noise: changing it generates a distinct deterministic sky layout.
    #[og::default(1)]
    pub seed: u32,
}
```

<sub>Module `atmosphere` line 385</sub>
