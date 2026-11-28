<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`art`](../art.md) · [index](../index.md)

<a id="type-ArtLinePlace"></a>

### `ArtLinePlace` (enum)

Where the style's line lies against a shape (ArtLine.place).

A string: one of the variants below. The zero value is `"outside"`.

| Variant | Doc |
|---|---|
| `"outside"` | Round the shape: the line grows the silhouette by its width. |
| `"inside"` | On the shape's own edge pixels: its size is unchanged. |
| `"both"` | Centred on the edge: half outside, half inside. |

```rust
/// Where the style's line lies against a shape (ArtLine.place).
pub enum ArtLinePlace {
    /// Round the shape: the line grows the silhouette by its width.
    outside,
    /// On the shape's own edge pixels: its size is unchanged.
    inside,
    /// Centred on the edge: half outside, half inside.
    both,
}
```

<sub>Module `art` line 65</sub>
