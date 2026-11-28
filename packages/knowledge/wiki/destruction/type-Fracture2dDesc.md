<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`destruction`](../destruction.md) · [index](../index.md)

<a id="type-Fracture2dDesc"></a>

### `Fracture2dDesc` (desc struct)

How og.destruction.fracture2d breaks a piece.

A desc: every field may be omitted and takes its default; `{}` is valid.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `pieces` | `number` | `8` | 1 … 256 | — | — | How many Voronoi pieces (fewer when some are under the terrain's minPiece cells). |

```rust
/// How og.destruction.fracture2d breaks a piece.
#[og::desc]
pub struct Fracture2dDesc {
    /// How many Voronoi pieces (fewer when some are under the terrain's minPiece cells).
    #[og::default(8)]
    #[og::min(1)]
    #[og::max(256)]
    pub pieces: u32,
}
```

<sub>Module `destruction` line 577</sub>
