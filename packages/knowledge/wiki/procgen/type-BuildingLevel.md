<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`procgen`](../procgen.md) · [index](../index.md)

<a id="type-BuildingLevel"></a>

### `BuildingLevel` (enum)

Which height of the ground under a building its ground floor stands at.

A string: one of the variants below. The zero value is `"lowest"`.

| Variant | Doc |
|---|---|
| `"lowest"` | The lowest: the floor meets the ground uphill, a plinth of foundation shows downhill. |
| `"highest"` | The highest: no wall is buried; the foundation shows downhill. |
| `"mean"` | The mean. |
| `"fixed"` | BuildingFoundation.height. |

```rust
/// Which height of the ground under a building its ground floor stands at.
pub enum BuildingLevel {
    /// The lowest: the floor meets the ground uphill, a plinth of foundation shows downhill.
    lowest,
    /// The highest: no wall is buried; the foundation shows downhill.
    highest,
    /// The mean.
    mean,
    /// BuildingFoundation.height.
    fixed,
}
```

<sub>Module `procgen` line 2173</sub>
