<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`art`](../art.md) · [index](../index.md)

<a id="type-ArtProjection"></a>

### `ArtProjection` (enum)

The projection of the style's camera (ArtCamera.projection).

A string: one of the variants below. The zero value is `"any"`.

| Variant | Doc |
|---|---|
| `"any"` | No constraint: the camera as the game makes it. |
| `"perspective"` | Perspective: far things smaller. |
| `"orthographic"` | Orthographic: every distance at one scale (2D, isometric, top-down tactics). |

```rust
/// The projection of the style's camera (ArtCamera.projection).
pub enum ArtProjection {
    /// No constraint: the camera as the game makes it.
    any,
    /// Perspective: far things smaller.
    perspective,
    /// Orthographic: every distance at one scale (2D, isometric, top-down tactics).
    orthographic,
}
```

<sub>Module `art` line 93</sub>
