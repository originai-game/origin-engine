<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`nav`](../nav.md) · [index](../index.md)

<a id="type-NavShapeKind"></a>

### `NavShapeKind` (enum)

What a NavShape is.

A string: one of the variants below. The zero value is `"box"`.

| Variant | Doc |
|---|---|
| `"box"` | An axis-aligned box from `min` to `max`. |
| `"orientedBox"` | A box of size `size` round `center`, turned `yaw` radians about +y. |
| `"cylinder"` | An upright cylinder of `radius` and `height` standing on `center`. |
| `"convex"` | A convex prism: `points` (x and z, either winding) from `min.y` to `max.y`. |

```rust
/// What a NavShape is.
pub enum NavShapeKind {
    /// An axis-aligned box from `min` to `max`.
    r#box,
    /// A box of size `size` round `center`, turned `yaw` radians about +y.
    orientedBox,
    /// An upright cylinder of `radius` and `height` standing on `center`.
    cylinder,
    /// A convex prism: `points` (x and z, either winding) from `min.y` to `max.y`.
    convex,
}
```

<sub>Module `nav` line 340</sub>
