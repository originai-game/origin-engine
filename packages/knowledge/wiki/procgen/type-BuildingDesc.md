<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`procgen`](../procgen.md) · [index](../index.md)

<a id="type-BuildingDesc"></a>

### `BuildingDesc` (desc struct)

A building from a footprint (a plot): foundation on the ground, storeys, facades split into parts with openings, a roof, rooms, doors and stairs. The engine lays out what the game states; every number and every piece is the game's.

A desc: every field may be omitted and takes its default; `{}` is valid.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `footprint` | `readonly Vector2[]` | `[]` | — | `m` | — | Corners in world x and z (a Vector2's y is z), either way round; the first edge is the front. |
| `plot` | `readonly Vector2[]` | `[]` | — | `m` | — | The plot it stands on, corners in world x and z, either way round: its outdoor steps stay inside it (straight out, else from a landing along the facade); empty: no bound. |
| `seed` | `number` | `0` | — | — | — | Seeds the extra doors' draws. |
| `ground` | `SplineGround \| null` | `null` | — | — | — | The ground under it; absent, it stands at foundation.height. |
| `foundation` | `BuildingFoundation` | `{ level: "lowest", height: 0, plinth: 0, depth: 0 }` | — | — | — | What it stands on. |
| `storeys` | `readonly BuildingStorey[]` | `[]` | — | — | — | Its storeys, from the ground up. |
| `wall` | `number` | `0.3` | ≥ 0.001 | `m` | — | The outer walls' thickness. |
| `openings` | `readonly BuildingOpening[]` | `[]` | — | — | — | The openings its facades and doors cut. |
| `facades` | `readonly BuildingFacade[]` | `[]` | — | — | — | The facades its walls may take. |
| `uses` | `readonly BuildingFacadeUse[]` | `[]` | — | — | — | Which facade each wall takes. |
| `roof` | `BuildingRoof` | `{ kind: "flat", angle: 35, upper: 0, rise: 0, overhang: 0, thickness: 0, parapet: 0, coping: 0 }` | — | — | — | Its roof. |
| `interior` | `BuildingInterior \| null` | `null` | — | — | — | Its rooms, doors and stairs; absent, its storeys are open. |
| `steps` | `BuildingSteps` | `{ riser: 0, tread: 0.3, margin: 0 }` | — | — | — | Steps down from its ground-floor doors. |
| `corner` | `number \| null` | `null` | — | — | — | A piece's kind placed at every outer corner of every storey (pilasters, drainpipes). |
| `courses` | `readonly BuildingCourse[]` | `[]` | — | — | — | Bands round the outer walls. |
| `quoins` | `BuildingQuoins \| null` | `null` | — | — | — | Blocks up the corners; absent, none. |

```rust
/// A building from a footprint (a plot): foundation on the ground, storeys, facades split into parts with openings, a roof, rooms, doors and stairs. The engine lays out what the game states; every number and every piece is the game's.
#[og::desc]
pub struct BuildingDesc {
    /// Corners in world x and z (a Vector2's y is z), either way round; the first edge is the front.
    #[og::unit(m)]
    pub footprint: List<Vector2>,
    /// The plot it stands on, corners in world x and z, either way round: its outdoor steps stay inside it (straight out, else from a landing along the facade); empty: no bound.
    #[og::unit(m)]
    pub plot: List<Vector2>,
    /// Seeds the extra doors' draws.
    pub seed: u32,
    /// The ground under it; absent, it stands at foundation.height.
    pub ground: Option<SplineGround>,
    /// What it stands on.
    pub foundation: BuildingFoundation,
    /// Its storeys, from the ground up.
    pub storeys: List<BuildingStorey>,
    /// The outer walls' thickness.
    #[og::default(0.3)]
    #[og::min(0.001)]
    #[og::unit(m)]
    pub wall: f64,
    /// The openings its facades and doors cut.
    pub openings: List<BuildingOpening>,
    /// The facades its walls may take.
    pub facades: List<BuildingFacade>,
    /// Which facade each wall takes.
    pub uses: List<BuildingFacadeUse>,
    /// Its roof.
    pub roof: BuildingRoof,
    /// Its rooms, doors and stairs; absent, its storeys are open.
    pub interior: Option<BuildingInterior>,
    /// Steps down from its ground-floor doors.
    pub steps: BuildingSteps,
    /// A piece's kind placed at every outer corner of every storey (pilasters, drainpipes).
    pub corner: Option<u32>,
    /// Bands round the outer walls.
    pub courses: List<BuildingCourse>,
    /// Blocks up the corners; absent, none.
    pub quoins: Option<BuildingQuoins>,
}
```

<sub>Module `procgen` line 2898</sub>
