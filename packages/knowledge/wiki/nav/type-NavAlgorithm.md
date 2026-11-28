<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`nav`](../nav.md) · [index](../index.md)

<a id="type-NavAlgorithm"></a>

### `NavAlgorithm` (enum)

The grid search a path query runs.

A string: one of the variants below. The zero value is `"jps"`.

| Variant | Doc |
|---|---|
| `"jps"` | Jump point search: the same optimal paths as A* with fewer nodes; on a grid with weighted cells it runs A*. |
| `"astar"` | A* over every cell. |

```rust
/// The grid search a path query runs.
pub enum NavAlgorithm {
    /// Jump point search: the same optimal paths as A* with fewer nodes; on a grid with weighted cells it runs A*.
    jps,
    /// A* over every cell.
    astar,
}
```

<sub>Module `nav` line 31</sub>
