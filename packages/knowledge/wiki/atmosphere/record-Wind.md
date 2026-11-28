<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`atmosphere`](../atmosphere.md) · [index](../index.md)

<a id="record-Wind"></a>

### `og.Wind` (resource)

The world's wind: where the air moves and how fast. Everything in the air moves in it and adds its own `wind`: vegetation leans downwind and sways in gusts (og.TerrainScatter, og.Grass, trees, og.Model with a sway: 0.05 of its height per m/s), og.Clouds drift, og.Weather slants, and the tick pushes og.Rope, og.Cloth, og.Garment and bodies with RigidBody.airDrag. Material shader hooks read it as `h.wind` (xyz where it blows, w the lean). Where RenderCapabilities.compute allows, vegetation reads one simulated field that carries og.WindMotor pushes. An og.Water's sea keeps its own wind.

Token `og.Wind`, registered under the schema name `og.Wind`; its value type is `Wind`.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `direction` | `Vector3` | `{ x: 1, y: 0, z: 0 }` | — | — | tunable | Where the wind blows: its horizontal part, normalised. |
| `speed` | `number` | `0` | 0 … 50 | `mps` | tunable | How fast the air moves, and the gusts travel downwind (3: a light breeze, 8: fresh, branches move; 20: a gale); 0 is still. |
| `gust` | `number` | `0.6` | 0 … 1 | `ratio` | tunable | How much the lean varies in the gusts: 0 a steady lean, 1 from upright to twice the mean. |
| `turbulence` | `number` | `0.3` | 0 … 1 | `ratio` | tunable | How much the wind swirls on its own between the gusts, where the renderer simulates it (RenderCapabilities.compute): 0 the gusts alone, 1 eddies as strong as the wind. |
| `gustSize` | `number` | `14` | 1 … 200 | `m` | tunable | How large the gust patches are. |

```rust
/// The world's wind: where the air moves and how fast. Everything in the air moves in it and adds its own `wind`: vegetation leans downwind and sways in gusts (og.TerrainScatter, og.Grass, trees, og.Model with a sway: 0.05 of its height per m/s), og.Clouds drift, og.Weather slants, and the tick pushes og.Rope, og.Cloth, og.Garment and bodies with RigidBody.airDrag. Material shader hooks read it as `h.wind` (xyz where it blows, w the lean). Where RenderCapabilities.compute allows, vegetation reads one simulated field that carries og.WindMotor pushes. An og.Water's sea keeps its own wind.
#[og::resource]
#[og::split(render3d)]
pub struct Wind {
    /// Where the wind blows: its horizontal part, normalised.
    #[og::default(1, 0, 0)]
    #[og::tunable]
    pub direction: Vector3,
    /// How fast the air moves, and the gusts travel downwind (3: a light breeze, 8: fresh, branches move; 20: a gale); 0 is still.
    #[og::min(0)]
    #[og::max(50)]
    #[og::unit(mps)]
    #[og::tunable]
    pub speed: f32,
    /// How much the lean varies in the gusts: 0 a steady lean, 1 from upright to twice the mean.
    #[og::default(0.6)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    #[og::tunable]
    pub gust: f32,
    /// How much the wind swirls on its own between the gusts, where the renderer simulates it (RenderCapabilities.compute): 0 the gusts alone, 1 eddies as strong as the wind.
    #[og::default(0.3)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    #[og::tunable]
    pub turbulence: f32,
    /// How large the gust patches are.
    #[og::default(14)]
    #[og::min(1)]
    #[og::max(200)]
    #[og::unit(m)]
    #[og::tunable]
    pub gustSize: f32,
}
```

<sub>Module `atmosphere` line 736</sub>
