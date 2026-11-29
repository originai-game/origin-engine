<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`procgen`](../procgen.md) · [index](../index.md)

<a id="type-CaveDesc"></a>

### `CaveDesc` (desc struct)

Caves by cellular automaton: each cell starts as wall by a draw on its own cell index, then every step a cell is wall when at least `birth` (open cells) or `survive` (wall cells) of its eight neighbours are. A cell depends on its index alone, so chunks at any x, y meet seamlessly.

A desc: every field may be omitted and takes its default; `{}` is valid.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `seed` | `number` | `0` | — | — | — | The stream's seed: `world.resource(og.Rng)`'s value `.fork("caves").seed`. |
| `x` | `number` | `0` | — | — | — | The first column's cell index (a chunk's place in an endless map). |
| `y` | `number` | `0` | — | — | — | The first row's cell index. |
| `width` | `number` | `64` | 1 … 4096 | — | — | Columns. |
| `height` | `number` | `64` | 1 … 4096 | — | — | Rows. |
| `fill` | `number` | `0` | 0 … 1 | `ratio` | — | The share of cells that start as wall (0 to 1; 0.45 is the classic). |
| `steps` | `number` | `0` | ≤ 64 | — | — | Automaton steps. |
| `birth` | `number` | `0` | ≤ 9 | — | — | An open cell turns wall with at least this many wall neighbours (5 is the classic). |
| `survive` | `number` | `0` | ≤ 9 | — | — | A wall cell stays wall with at least this many wall neighbours (4 is the classic). |

```rust
/// Caves by cellular automaton: each cell starts as wall by a draw on its own cell index, then every step a cell is wall when at least `birth` (open cells) or `survive` (wall cells) of its eight neighbours are. A cell depends on its index alone, so chunks at any x, y meet seamlessly.
#[og::desc]
pub struct CaveDesc {
    /// The stream's seed: `world.resource(og.Rng)`'s value `.fork("caves").seed`.
    pub seed: u32,
    /// The first column's cell index (a chunk's place in an endless map).
    pub x: i32,
    /// The first row's cell index.
    pub y: i32,
    /// Columns.
    #[og::default(64)]
    #[og::min(1)]
    #[og::max(4096)]
    pub width: u32,
    /// Rows.
    #[og::default(64)]
    #[og::min(1)]
    #[og::max(4096)]
    pub height: u32,
    /// The share of cells that start as wall (0 to 1; 0.45 is the classic).
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub fill: f32,
    /// Automaton steps.
    #[og::max(64)]
    pub steps: u32,
    /// An open cell turns wall with at least this many wall neighbours (5 is the classic).
    #[og::max(9)]
    pub birth: u32,
    /// A wall cell stays wall with at least this many wall neighbours (4 is the classic).
    #[og::max(9)]
    pub survive: u32,
}
```

<sub>Module `procgen` line 554</sub>
