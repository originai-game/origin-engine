<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`render`](../render.md) · [index](../index.md)

<a id="type-Light2DKind"></a>

### `Light2DKind` (enum)

What shape of light a Light2D is.

A string: one of the variants below. The zero value is `"point"`.

| Variant | Doc |
|---|---|
| `"point"` | Light all around its position, to radius. |
| `"spot"` | A cone along the entity's local +x (turned with its Transform about z), innerAngle to outerAngle either side of the axis, to distance. |
| `"global"` | Light on every lit pixel of its layers at full intensity, from the direction of the entity's local +x at height (for normal maps); no distance and no shadows. |

```rust
/// What shape of light a Light2D is.
pub enum Light2DKind {
    /// Light all around its position, to radius.
    point,
    /// A cone along the entity's local +x (turned with its Transform about z), innerAngle to outerAngle either side of the axis, to distance.
    spot,
    /// Light on every lit pixel of its layers at full intensity, from the direction of the entity's local +x at height (for normal maps); no distance and no shadows.
    global,
}
```

<sub>Module `render` line 2397</sub>
