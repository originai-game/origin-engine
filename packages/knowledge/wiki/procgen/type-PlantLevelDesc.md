<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`procgen`](../procgen.md) · [index](../index.md)

<a id="type-PlantLevelDesc"></a>

### `PlantLevelDesc` (desc struct)

Growth parameters for one branch level (level 0 is the trunk).

A desc: every field may be omitted and takes its default; `{}` is valid.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `length` | `number` | `1` | ≥ 0 | `m` | — | Branch length. |
| `radius` | `number` | `0.6` | ≥ 0 | — | — | Trunk base radius in metres, or child radius as a share of parent radius. |
| `sections` | `number` | `4` | 1 … 32 | — | — | Segments along the branch length. |
| `segments` | `number` | `4` | 3 … 32 | — | — | Radial sides around the branch. |
| `taper` | `number` | `0.6` | 0 … 1 | `ratio` | — | Radius loss towards branch tip (0..1). |
| `gnarliness` | `number` | `0.1` | 0 … 2 | — | — | Random angular wander per section (radians). |
| `twist` | `number` | `0` | -3.1416 … 3.1416 | — | — | Axial twist per section (radians). |
| `children` | `number` | `3` | ≤ 64 | — | — | Child branches spawned per parent branch. |
| `angle` | `number` | `50` | 0 … 175 | `deg` | — | Branching angle from parent. |
| `start` | `number` | `0.3` | 0 … 1 | `ratio` | — | Fractional distance along parent where children begin (0..1). |

```rust
/// Growth parameters for one branch level (level 0 is the trunk).
#[og::desc]
pub struct PlantLevelDesc {
    /// Branch length.
    #[og::default(1)]
    #[og::min(0)]
    #[og::unit(m)]
    pub length: f32,
    /// Trunk base radius in metres, or child radius as a share of parent radius.
    #[og::default(0.6)]
    #[og::min(0)]
    pub radius: f32,
    /// Segments along the branch length.
    #[og::default(4)]
    #[og::min(1)]
    #[og::max(32)]
    pub sections: u32,
    /// Radial sides around the branch.
    #[og::default(4)]
    #[og::min(3)]
    #[og::max(32)]
    pub segments: u32,
    /// Radius loss towards branch tip (0..1).
    #[og::default(0.6)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub taper: f32,
    /// Random angular wander per section (radians).
    #[og::default(0.1)]
    #[og::min(0)]
    #[og::max(2)]
    pub gnarliness: f32,
    /// Axial twist per section (radians).
    #[og::min(-3.1416)]
    #[og::max(3.1416)]
    pub twist: f32,
    /// Child branches spawned per parent branch.
    #[og::default(3)]
    #[og::max(64)]
    pub children: u32,
    /// Branching angle from parent.
    #[og::default(50)]
    #[og::min(0)]
    #[og::max(175)]
    #[og::unit(deg)]
    pub angle: f32,
    /// Fractional distance along parent where children begin (0..1).
    #[og::default(0.3)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub start: f32,
}
```

<sub>Module `procgen` line 3128</sub>
