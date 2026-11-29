<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`render`](../render.md) · [index](../index.md)

<a id="type-CsgOp"></a>

### `CsgOp` (enum)

A boolean operation on two solids.

A string: one of the variants below. The zero value is `"union"`.

| Variant | Doc |
|---|---|
| `"union"` | Everything in either: a + b. |
| `"subtract"` | What of a is not in b: a - b (holes, notches, a dice's pips). |
| `"intersect"` | What is in both. |

```rust
/// A boolean operation on two solids.
pub enum CsgOp {
    /// Everything in either: a + b.
    union,
    /// What of a is not in b: a - b (holes, notches, a dice's pips).
    subtract,
    /// What is in both.
    intersect,
}
```

<sub>Module `render` line 4291</sub>
