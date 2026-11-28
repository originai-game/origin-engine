<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`load`](../load.md) · [index](../index.md)

<a id="type-ImageInfo"></a>

### `ImageInfo` (struct)

What a ready uncooked image holds.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `texture` | `Texture` | `0` | — | — | — | The texture: og.render.sprite, a document's `<img>` and material maps draw it like a cooked one. |
| `width` | `number` | `0` | — | — | — | Its width in texels. |
| `height` | `number` | `0` | — | — | — | Its height in texels. |

```rust
/// What a ready uncooked image holds.
pub struct ImageInfo {
    /// The texture: og.render.sprite, a document's `<img>` and material maps draw it like a cooked one.
    pub texture: Texture,
    /// Its width in texels.
    pub width: u32,
    /// Its height in texels.
    pub height: u32,
}
```

<sub>Module `load` line 857</sub>
