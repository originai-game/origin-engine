<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`procgen`](../procgen.md) · [index](../index.md)

<a id="type-SplineFacing"></a>

### `SplineFacing` (enum)

Which way an instance laid along a spline faces (its +Z).

A string: one of the variants below. The zero value is `"along"`.

| Variant | Doc |
|---|---|
| `"along"` | Along the direction of travel. |
| `"outward"` | Away from the line (right of it for an offset at or past 0, left below). |
| `"inward"` | Toward the line. |
| `"random"` | Any turn about y. |

```rust
/// Which way an instance laid along a spline faces (its +Z).
pub enum SplineFacing {
    /// Along the direction of travel.
    along,
    /// Away from the line (right of it for an offset at or past 0, left below).
    outward,
    /// Toward the line.
    inward,
    /// Any turn about y.
    random,
}
```

<sub>Module `procgen` line 2373</sub>
