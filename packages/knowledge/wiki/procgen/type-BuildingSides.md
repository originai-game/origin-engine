<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`procgen`](../procgen.md) · [index](../index.md)

<a id="type-BuildingSides"></a>

### `BuildingSides` (enum)

Which walls of a storey a facade goes on.

A string: one of the variants below. The zero value is `"all"`.

| Variant | Doc |
|---|---|
| `"all"` | Every wall. |
| `"front"` | The footprint's first edge. |
| `"back"` | The edges facing away from the front. |
| `"sides"` | The others. |

```rust
/// Which walls of a storey a facade goes on.
pub enum BuildingSides {
    /// Every wall.
    all,
    /// The footprint's first edge.
    front,
    /// The edges facing away from the front.
    back,
    /// The others.
    sides,
}
```

<sub>Module `procgen` line 2707</sub>
