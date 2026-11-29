<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`physics`](../physics.md) · [index](../index.md)

<a id="record-WaterLine"></a>

### `og.WaterLine` (component)

2D shallow water: a width × depth pool at the entity's y, centred on its x. Waves travel at sqrt(gravity × depth), with CFL substeps and reflecting walls. Bodies crossing splash it and float by buoyancy; og.Water2D draws it.

Token `og.WaterLine`, registered under the schema name `og.WaterLine`; its value type is `WaterLine`.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `width` | `number` | `12` | ≥ 0.1 | `m` | tunable | The pool's width. |
| `depth` | `number` | `3` | ≥ 0 | `m` | tunable | The pool's depth below the surface. |
| `columns` | `number` | `96` | 4 … 512 | — | — | Grid points along the surface. |
| `damping` | `number` | `2.5` | ≥ 0 | `perSecond` | tunable | Exponential horizontal momentum damping per second; zero preserves motion. |
| `splash` | `number` | `0.04` | ≥ 0 | — | tunable | How strongly crossing bodies splash. |
| `buoyancy` | `number` | `12` | ≥ 0 | — | tunable | The upward force on a submerged body per square metre of its box under water (0: bodies sink). |
| `drag` | `number` | `2` | ≥ 0 | `perSecond` | tunable | How much a submerged body's velocity is slowed. |

```rust
/// 2D shallow water: a width × depth pool at the entity's y, centred on its x. Waves travel at sqrt(gravity × depth), with CFL substeps and reflecting walls. Bodies crossing splash it and float by buoyancy; og.Water2D draws it.
#[og::component]
pub struct WaterLine {
    /// The pool's width.
    #[og::default(12)]
    #[og::min(0.1)]
    #[og::unit(m)]
    #[og::tunable]
    pub width: f32,
    /// The pool's depth below the surface.
    #[og::default(3)]
    #[og::min(0)]
    #[og::unit(m)]
    #[og::tunable]
    pub depth: f32,
    /// Grid points along the surface.
    #[og::default(96)]
    #[og::min(4)]
    #[og::max(512)]
    pub columns: u32,
    /// Exponential horizontal momentum damping per second; zero preserves motion.
    #[og::default(2.5)]
    #[og::min(0)]
    #[og::unit(perSecond)]
    #[og::tunable]
    pub damping: f32,
    /// How strongly crossing bodies splash.
    #[og::default(0.04)]
    #[og::min(0)]
    #[og::tunable]
    pub splash: f32,
    /// The upward force on a submerged body per square metre of its box under water (0: bodies sink).
    #[og::default(12)]
    #[og::min(0)]
    #[og::tunable]
    pub buoyancy: f32,
    /// How much a submerged body's velocity is slowed.
    #[og::default(2)]
    #[og::min(0)]
    #[og::unit(perSecond)]
    #[og::tunable]
    pub drag: f32,
}
```

<sub>Module `physics` line 2216</sub>
