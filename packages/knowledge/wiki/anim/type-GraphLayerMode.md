<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`anim`](../anim.md) · [index](../index.md)

<a id="type-GraphLayerMode"></a>

### `GraphLayerMode` (enum)

How a graph layer combines poses.

A string: one of the variants below. The zero value is `"override"`.

| Variant | Doc |
|---|---|
| `"override"` | Replace the pose below by the layer weight. |
| `"additive"` | Add the difference from the motion's first frame. |

```rust
/// How a graph layer combines poses.
pub enum GraphLayerMode {
    /// Replace the pose below by the layer weight.
    r#override,
    /// Add the difference from the motion's first frame.
    additive,
}
```

<sub>Module `anim` line 759</sub>
