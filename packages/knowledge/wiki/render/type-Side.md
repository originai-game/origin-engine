<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`render`](../render.md) · [index](../index.md)

<a id="type-Side"></a>

### `Side` (enum)

Which faces are drawn, as three.js FrontSide, BackSide and DoubleSide.

A string: one of the variants below. The zero value is `"front"`.

| Variant | Doc |
|---|---|
| `"front"` | Front faces only. |
| `"back"` | Back faces only. |
| `"double"` | Both. |

```rust
/// Which faces are drawn, as three.js FrontSide, BackSide and DoubleSide.
pub enum Side {
    /// Front faces only.
    front,
    /// Back faces only.
    back,
    /// Both.
    double,
}
```

<sub>Module `render` line 51</sub>
