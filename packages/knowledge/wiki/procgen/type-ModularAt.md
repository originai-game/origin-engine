<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`procgen`](../procgen.md) · [index](../index.md)

<a id="type-ModularAt"></a>

### `ModularAt` (enum)

Where a modular rule places its piece. A piece's +z faces the space it serves.

A string: one of the variants below. The zero value is `"floor"`.

| Variant | Doc |
|---|---|
| `"floor"` | A space cell's floor, at its centre (`outside`: the cell below). |
| `"ceiling"` | A space cell's ceiling, at its centre under the slab above (`outside`: the cell above). |
| `"wall"` | The face between a space cell and a solid one, at the edge's middle (`outside`: the solid cell). |
| `"cornerIn"` | A lattice point with one space cell of four (a room's corner); its +x+z quadrant is that cell. |
| `"cornerOut"` | A lattice point with three space cells of four (a wall's end); its +x+z quadrant is opposite the solid one. |
| `"threshold"` | The edge between two space cells of different values (a doorway), facing `inside`'s cell. |
| `"stairs"` | A stairs cell, at its centre on its floor, facing up the flight (`outside`: the cell above). |

```rust
/// Where a modular rule places its piece. A piece's +z faces the space it serves.
pub enum ModularAt {
    /// A space cell's floor, at its centre (`outside`: the cell below).
    floor,
    /// A space cell's ceiling, at its centre under the slab above (`outside`: the cell above).
    ceiling,
    /// The face between a space cell and a solid one, at the edge's middle (`outside`: the solid cell).
    wall,
    /// A lattice point with one space cell of four (a room's corner); its +x+z quadrant is that cell.
    cornerIn,
    /// A lattice point with three space cells of four (a wall's end); its +x+z quadrant is opposite the solid one.
    cornerOut,
    /// The edge between two space cells of different values (a doorway), facing `inside`'s cell.
    threshold,
    /// A stairs cell, at its centre on its floor, facing up the flight (`outside`: the cell above).
    stairs,
}
```

<sub>Module `procgen` line 2979</sub>
