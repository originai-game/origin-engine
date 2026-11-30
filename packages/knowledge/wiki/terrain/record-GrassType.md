<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`terrain`](../terrain.md) · [index](../index.md)

<a id="record-GrassType"></a>

### `og.GrassType` (component)

Another kind of blade for og.Grass fields that list this entity in their `types`: its shape and colours replace the field's for the clumps that grow it, the rest (density, wind, lighting, dryness) is the field's.

Token `og.GrassType`, registered under the schema name `og.GrassType`; its value type is `GrassType`.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `height` | `number` | `0.45` | 0 … 4 | `m` | tunable | The tallest blade of this kind. |
| `width` | `number` | `0.012` | 0 … 0.5 | `m` | tunable | A blade's width at its root. |
| `curve` | `number` | `0.5` | 0 … 1 | `ratio` | tunable | How far its blades droop along their length: 0 straight, 1 arching over. |
| `baseColor` | `Color` | `{ r: 0.04, g: 0.085, b: 0.024 }` | — | — | — | The roots' colour (linear). |
| `tipColor` | `Color` | `{ r: 0.235, g: 0.39, b: 0.11 }` | — | — | — | The tips' colour (linear): a flower's petals. |
| `share` | `number` | `1` | 0 … 100 | — | tunable | How many clumps grow this kind for each one of the field's own, where no typeMap says. |

```rust
/// Another kind of blade for og.Grass fields that list this entity in their `types`: its shape and colours replace the field's for the clumps that grow it, the rest (density, wind, lighting, dryness) is the field's.
#[og::component]
pub struct GrassType {
    /// The tallest blade of this kind.
    #[og::default(0.45)]
    #[og::min(0)]
    #[og::max(4)]
    #[og::unit(m)]
    #[og::tunable]
    pub height: f32,
    /// A blade's width at its root.
    #[og::default(0.012)]
    #[og::min(0)]
    #[og::max(0.5)]
    #[og::unit(m)]
    #[og::tunable]
    pub width: f32,
    /// How far its blades droop along their length: 0 straight, 1 arching over.
    #[og::default(0.5)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    #[og::tunable]
    pub curve: f32,
    /// The roots' colour (linear).
    #[og::default(0.04, 0.085, 0.024)]
    pub baseColor: Color,
    /// The tips' colour (linear): a flower's petals.
    #[og::default(0.235, 0.39, 0.11)]
    pub tipColor: Color,
    /// How many clumps grow this kind for each one of the field's own, where no typeMap says.
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(100)]
    #[og::tunable]
    pub share: f32,
}
```

<sub>Module `terrain` line 438</sub>
