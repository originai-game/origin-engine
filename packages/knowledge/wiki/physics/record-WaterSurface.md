<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`physics`](../physics.md) · [index](../index.md)

<a id="record-WaterSurface"></a>

### `og.WaterSurface` (component)

3D height-field water centred on the entity at its rest level. Waves travel at waveSpeed with CFL substeps; moving hulls raise wakes. Finite-depth volumes merge by the highest enclosing level. og.Water on the same entity draws its heights.

Token `og.WaterSurface`, registered under the schema name `og.WaterSurface`; its value type is `WaterSurface`.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `resolution` | `number` | `64` | 8 … 256 | — | — | Grid points along each side. |
| `size` | `number` | `16` | ≥ 0.1 | `m` | tunable | The side of the square of water. |
| `depth` | `number` | `10` | ≥ 0 | `m` | tunable | Vertical depth below the surface; zero disables the water volume. |
| `waveSpeed` | `number` | `3` | ≥ 0 | `mps` | tunable | How fast waves travel. |
| `damping` | `number` | `0.9` | 0 … 100 | `perSecond` | tunable | Exponential wave velocity damping per second; zero preserves motion. |
| `spongeWidth` | `number` | `0` | ≥ 0 | `m` | tunable | Width of the absorbing border; zero disables it. |
| `spongeDamping` | `number` | `0` | ≥ 0 | `perSecond` | tunable | Extra exponential damping at the outer edge; zero disables it. |
| `splash` | `number` | `1` | ≥ 0 | — | tunable | How strongly bodies push waves. |
| `buoyancy` | `number` | `9.81` | ≥ 0 | — | tunable | Upward force per displaced cubic metre. Planar convex hulls and oriented boxes use clipped volume; other shapes approximate the immersed fraction. Zero disables lift. |
| `drag` | `number` | `1.5` | ≥ 0 | `perSecond` | tunable | How much a submerged body's velocity is slowed. |

```rust
/// 3D height-field water centred on the entity at its rest level. Waves travel at waveSpeed with CFL substeps; moving hulls raise wakes. Finite-depth volumes merge by the highest enclosing level. og.Water on the same entity draws its heights.
#[og::component]
pub struct WaterSurface {
    /// Grid points along each side.
    #[og::default(64)]
    #[og::min(8)]
    #[og::max(256)]
    pub resolution: u32,
    /// The side of the square of water.
    #[og::default(16)]
    #[og::min(0.1)]
    #[og::unit(m)]
    #[og::tunable]
    pub size: f32,
    /// Vertical depth below the surface; zero disables the water volume.
    #[og::default(10)]
    #[og::min(0)]
    #[og::unit(m)]
    #[og::tunable]
    pub depth: f32,
    /// How fast waves travel.
    #[og::default(3)]
    #[og::min(0)]
    #[og::unit(mps)]
    #[og::tunable]
    pub waveSpeed: f32,
    /// Exponential wave velocity damping per second; zero preserves motion.
    #[og::default(0.9)]
    #[og::min(0)]
    #[og::max(100)]
    #[og::unit(perSecond)]
    #[og::tunable]
    pub damping: f32,
    /// Width of the absorbing border; zero disables it.
    #[og::min(0)]
    #[og::unit(m)]
    #[og::tunable]
    pub spongeWidth: f32,
    /// Extra exponential damping at the outer edge; zero disables it.
    #[og::min(0)]
    #[og::unit(perSecond)]
    #[og::tunable]
    pub spongeDamping: f32,
    /// How strongly bodies push waves.
    #[og::default(1)]
    #[og::min(0)]
    #[og::tunable]
    pub splash: f32,
    /// Upward force per displaced cubic metre. Planar convex hulls and oriented boxes use clipped volume; other shapes approximate the immersed fraction. Zero disables lift.
    #[og::default(9.81)]
    #[og::min(0)]
    #[og::tunable]
    pub buoyancy: f32,
    /// How much a submerged body's velocity is slowed.
    #[og::default(1.5)]
    #[og::min(0)]
    #[og::unit(perSecond)]
    #[og::tunable]
    pub drag: f32,
}
```

<sub>Module `physics` line 2163</sub>
