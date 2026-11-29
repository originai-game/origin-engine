<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`procgen`](../procgen.md) · [index](../index.md)

<a id="type-BuildingSize"></a>

### `BuildingSize` (enum)

How a facade part takes its length along a wall.

A string: one of the variants below. The zero value is `"abs"`.

| Variant | Doc |
|---|---|
| `"abs"` | Exactly its length. |
| `"fill"` | Its length, stretched with the other fill parts to what the absolute parts leave. |
| `"repeat"` | As many copies of its length as fit, stretched to fill (at least one). |

```rust
/// How a facade part takes its length along a wall.
pub enum BuildingSize {
    /// Exactly its length.
    abs,
    /// Its length, stretched with the other fill parts to what the absolute parts leave.
    fill,
    /// As many copies of its length as fit, stretched to fill (at least one).
    repeat,
}
```

<sub>Module `procgen` line 2674</sub>
