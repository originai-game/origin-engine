<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`procgen`](../procgen.md) · [index](../index.md)

<a id="type-BuildingDressing"></a>

### `BuildingDressing` (struct)

An opening's dressing, built as parts: `frame` (its frame and glazing bars), `glass` or `leaf`, `sill`, `lintel`, `canopy`.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `frame` | `number` | `0` | ≥ 0 | `m` | — | The frame's width across its face (0: none). |
| `frameDepth` | `number` | `0` | ≥ 0 | `m` | — | The frame's depth into the wall. |
| `inset` | `number` | `0` | ≥ 0 | `m` | — | Metres the frame sits in from the wall's outer face (the reveal showing in front of it). |
| `fill` | `BuildingFill` | `"none"` | — | — | — | What fills it. |
| `mullions` | `number` | `0` | — | — | — | Vertical glazing bars. |
| `transoms` | `number` | `0` | — | — | — | Horizontal glazing bars. |
| `bar` | `number` | `0` | ≥ 0 | `m` | — | A glazing bar's width. |
| `sill` | `BuildingTrim \| null` | `null` | — | — | — | A sill under a window; absent, none (a door never has one). |
| `lintel` | `BuildingTrim \| null` | `null` | — | — | — | A lintel over it; absent, none. |
| `canopy` | `BuildingTrim \| null` | `null` | — | — | — | A canopy over the lintel (or the head); absent, none. |

```rust
/// An opening's dressing, built as parts: `frame` (its frame and glazing bars), `glass` or `leaf`, `sill`, `lintel`, `canopy`.
pub struct BuildingDressing {
    /// The frame's width across its face (0: none).
    #[og::min(0)]
    #[og::unit(m)]
    pub frame: f64,
    /// The frame's depth into the wall.
    #[og::min(0)]
    #[og::unit(m)]
    pub frameDepth: f64,
    /// Metres the frame sits in from the wall's outer face (the reveal showing in front of it).
    #[og::min(0)]
    #[og::unit(m)]
    pub inset: f64,
    /// What fills it.
    pub fill: BuildingFill,
    /// Vertical glazing bars.
    pub mullions: u32,
    /// Horizontal glazing bars.
    pub transoms: u32,
    /// A glazing bar's width.
    #[og::min(0)]
    #[og::unit(m)]
    pub bar: f64,
    /// A sill under a window; absent, none (a door never has one).
    pub sill: Option<BuildingTrim>,
    /// A lintel over it; absent, none.
    pub lintel: Option<BuildingTrim>,
    /// A canopy over the lintel (or the head); absent, none.
    pub canopy: Option<BuildingTrim>,
}
```

<sub>Module `procgen` line 2688</sub>
