<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`anim`](../anim.md) · [index](../index.md)

<a id="type-GraphMotion"></a>

### `GraphMotion` (union)

A named clip leaf or blend; the kind selects its fields.

Tagged by `kind`.

| Case | Payload | Doc |
|---|---|---|
| `kind: "clip"` | [`GraphClip`](../anim/type-GraphClip.md#type-GraphClip) | A named clip leaf. |
| `kind: "blend1d"` | [`GraphBlend1d`](../anim/type-GraphBlend1d.md#type-GraphBlend1d) | Linear interpolation between threshold children. |
| `kind: "blend2d"` | [`GraphBlend2d`](../anim/type-GraphBlend2d.md#type-GraphBlend2d) | Gradient-band interpolation between points. |

```rust
/// A named clip leaf or blend; the kind selects its fields.
#[og::union(tag = "kind")]
pub enum GraphMotion {
    /// A named clip leaf.
    clip(GraphClip),
    /// Linear interpolation between threshold children.
    blend1d(GraphBlend1d),
    /// Gradient-band interpolation between points.
    blend2d(GraphBlend2d),
}
```

<sub>Module `anim` line 748</sub>
