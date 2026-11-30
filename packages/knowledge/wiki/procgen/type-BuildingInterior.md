<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`procgen`](../procgen.md) · [index](../index.md)

<a id="type-BuildingInterior"></a>

### `BuildingInterior` (struct)

Each storey's floor planned into rooms by recursive cuts square to the front, each cut a partition wall with a door, so every room is reached. The facades are solved first: a cut meets the outer walls between their openings (on a pier), never across the 1.1 m hall behind an outer door, never through the stair well below.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `rooms` | `readonly number[]` | `[]` | — | — | — | Each room's share of a storey's floor, in the order they are laid out. |
| `partition` | `number` | `0.12` | ≥ 0.001 | `m` | — | A partition wall's thickness. |
| `door` | `number` | `0` | — | — | — | The opening of every inner door, its index in BuildingDesc.openings. |
| `loops` | `number` | `0` | 0 … 1 | `ratio` | — | The chance two rooms beside one cut, other than the pair it already joins, get a door too. |
| `stairs` | `BuildingStairs \| null` | `null` | — | — | — | Stairs up to each next storey; absent, none. |
| `furnish` | `readonly BuildingFurnish[]` | `[]` | — | — | — | The groups of pieces its rooms take by role, rule by rule in order: each places among what the rules before it placed. |

```rust
/// Each storey's floor planned into rooms by recursive cuts square to the front, each cut a partition wall with a door, so every room is reached. The facades are solved first: a cut meets the outer walls between their openings (on a pier), never across the 1.1 m hall behind an outer door, never through the stair well below.
pub struct BuildingInterior {
    /// Each room's share of a storey's floor, in the order they are laid out.
    pub rooms: List<f64>,
    /// A partition wall's thickness.
    #[og::default(0.12)]
    #[og::min(0.001)]
    #[og::unit(m)]
    pub partition: f64,
    /// The opening of every inner door, its index in BuildingDesc.openings.
    pub door: u32,
    /// The chance two rooms beside one cut, other than the pair it already joins, get a door too.
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub loops: f64,
    /// Stairs up to each next storey; absent, none.
    pub stairs: Option<BuildingStairs>,
    /// The groups of pieces its rooms take by role, rule by rule in order: each places among what the rules before it placed.
    pub furnish: List<BuildingFurnish>,
}
```

<sub>Module `procgen` line 2844</sub>
