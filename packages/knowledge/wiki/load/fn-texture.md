<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`load`](../load.md) · [index](../index.md)

<a id="fn-texture"></a>

### `og.load.texture`

Load a cooked texture for og.render.sprite and a document's `<img>`, as three.js TextureLoader.load.

Sources are PNG, JPEG or KTX2 files imported with `file.import({ kind: "texture", ... })`. A KTX2's `KTXorientation` and `KTXswizzle` are honoured: one that is not `rd` and `rgba` is decoded, flipped to rows top to bottom and swizzled, and cooked again; one that is (Basis ETC1S or UASTC, or RGBA8, of a colour or linear kind) is taken as it is.

Also known as: image, picture, Texture2D, three.js TextureLoader, load a PNG, sprite image

```ts
og.load.texture(world: World, path: string): Result<Texture>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world whose renderer owns the texture. |
| `path` | `string` | no | The texture's asset id, such as `textures/stone.png`. |

**Returns** `Result<Texture>`.

Binding symbol `og_load_texture` · publish builds: kept

```rust
/// Load a cooked texture for og.render.sprite and a document's `<img>`, as three.js TextureLoader.load.
/// Sources are PNG, JPEG or KTX2 files imported with `file.import({ kind: "texture", ... })`. A KTX2's `KTXorientation` and `KTXswizzle` are honoured: one that is not `rd` and `rgba` is decoded, flipped to rows top to bottom and swizzled, and cooked again; one that is (Basis ETC1S or UASTC, or RGBA8, of a colour or linear kind) is taken as it is.
#[og::aliases("image, picture, Texture2D, three.js TextureLoader, load a PNG, sprite image")]
pub fn texture(
    /// The world whose renderer owns the texture.
    world: World,
    /// The texture's asset id, such as `textures/stone.png`.
    path: String,
) -> Result<Texture> {
}
```

<sub>Module `load` line 533</sub>
