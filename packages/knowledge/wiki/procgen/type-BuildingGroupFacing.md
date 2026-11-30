<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`procgen`](../procgen.md) · [index](../index.md)

<a id="type-BuildingGroupFacing"></a>

### `BuildingGroupFacing` (enum)

Which way a satellite faces.

A string: one of the variants below. The zero value is `"toward"`.

| Variant | Doc |
|---|---|
| `"toward"` | Toward the main piece (chairs round a table, a low table before a sofa). |
| `"along"` | The way the main piece faces (side tables at a bed's head, counters in a run). |

```rust
/// Which way a satellite faces.
pub enum BuildingGroupFacing {
    /// Toward the main piece (chairs round a table, a low table before a sofa).
    toward,
    /// The way the main piece faces (side tables at a bed's head, counters in a run).
    along,
}
```

<sub>Module `procgen` line 3004</sub>
