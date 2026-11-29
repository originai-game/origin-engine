<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`procgen`](../procgen.md) · [index](../index.md)

<a id="type-ModularDesc"></a>

### `ModularDesc` (desc struct)

A modular kit over a 3D grid: levels of cells stacked from the bottom, each cell the game's value (stack og.procgen.bsp's, roomGraph's or caves' cells, or wfc tiles mapped to values, one level after another).

A desc: every field may be omitted and takes its default; `{}` is valid.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `seed` | `number` | `0` | — | — | — | Seeds the piece draws: `world.resource(og.Rng)`'s value `.fork("kit").seed`. |
| `width` | `number` | `0` | ≤ 4096 | — | — | Columns, along x (at least 1). |
| `depth` | `number` | `0` | ≤ 4096 | — | — | Rows, along z (at least 1). |
| `levels` | `number` | `1` | 1 … 256 | — | — | Levels, from the bottom. |
| `cells` | `Uint8Array` | — | — | — | — | width × depth × levels values: level 0 first, each level row-major from the top (row r at z = r · size), as the 2D generators write them. |
| `turns` | `Uint8Array` | — | — | — | — | Each cell's quarter turns clockwise seen from above (empty: none): a floor's, a ceiling's and a flight's. |
| `size` | `number` | `0` | — | `m` | — | A cell's side. |
| `storey` | `number` | `0` | — | `m` | — | A level's height, floor to floor. |
| `space` | `readonly number[]` | `[]` | — | — | — | The values that are space (rooms, corridors, doors); every other value is solid. |
| `stairs` | `readonly number[]` | `[]` | — | — | — | The values that are a flight rising one level up its turned +z, into the space above; a run of them with one turn is one flight. |
| `rules` | `readonly ModularRule[]` | `[]` | — | — | — | The rules, first match wins. |
| `shell` | `ModularShell \| null` | `null` | — | — | — | The surfaces as meshes (absent: pieces only). |

```rust
/// A modular kit over a 3D grid: levels of cells stacked from the bottom, each cell the game's value (stack og.procgen.bsp's, roomGraph's or caves' cells, or wfc tiles mapped to values, one level after another).
#[og::desc]
pub struct ModularDesc {
    /// Seeds the piece draws: `world.resource(og.Rng)`'s value `.fork("kit").seed`.
    pub seed: u32,
    /// Columns, along x (at least 1).
    #[og::max(4096)]
    pub width: u32,
    /// Rows, along z (at least 1).
    #[og::max(4096)]
    pub depth: u32,
    /// Levels, from the bottom.
    #[og::default(1)]
    #[og::min(1)]
    #[og::max(256)]
    pub levels: u32,
    /// width × depth × levels values: level 0 first, each level row-major from the top (row r at z = r · size), as the 2D generators write them.
    pub cells: Uint8Array,
    /// Each cell's quarter turns clockwise seen from above (empty: none): a floor's, a ceiling's and a flight's.
    pub turns: Uint8Array,
    /// A cell's side.
    #[og::unit(m)]
    pub size: f64,
    /// A level's height, floor to floor.
    #[og::unit(m)]
    pub storey: f64,
    /// The values that are space (rooms, corridors, doors); every other value is solid.
    pub space: List<u32>,
    /// The values that are a flight rising one level up its turned +z, into the space above; a run of them with one turn is one flight.
    pub stairs: List<u32>,
    /// The rules, first match wins.
    pub rules: List<ModularRule>,
    /// The surfaces as meshes (absent: pieces only).
    pub shell: Option<ModularShell>,
}
```

<sub>Module `procgen` line 3029</sub>
