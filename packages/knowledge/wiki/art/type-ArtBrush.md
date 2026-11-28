<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`art`](../art.md) · [index](../index.md)

<a id="type-ArtBrush"></a>

### `ArtBrush` (enum)

The brush a sprite's baked line is drawn with (ArtLine.brush), as Pixelorama's outline effect draws it: which texels within ArtLine.width of the shape's edge take the line.

A string: one of the variants below. The zero value is `"diamond"`.

| Variant | Doc |
|---|---|
| `"diamond"` | The texels within width steps along the grid (\|dx\| + \|dy\| at most width): a 1-pixel line touches the four sides and leaves the corners, the classic pixel-art outline. |
| `"circle"` | The texels within a disc of radius width + 0.5: rounder corners on wide lines. |
| `"square"` | Every texel within width across and down: the line fills the corners, so a 1-pixel line touches all eight neighbours. |

```rust
/// The brush a sprite's baked line is drawn with (ArtLine.brush), as Pixelorama's outline effect draws it: which texels within ArtLine.width of the shape's edge take the line.
pub enum ArtBrush {
    /// The texels within width steps along the grid (|dx| + |dy| at most width): a 1-pixel line touches the four sides and leaves the corners, the classic pixel-art outline.
    diamond,
    /// The texels within a disc of radius width + 0.5: rounder corners on wide lines.
    circle,
    /// Every texel within width across and down: the line fills the corners, so a 1-pixel line touches all eight neighbours.
    square,
}
```

<sub>Module `art` line 79</sub>
