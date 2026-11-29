<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`render`](../render.md) · [index](../index.md)

<a id="type-BoxGeometryDesc"></a>

### `BoxGeometryDesc` (desc struct)

A box centred at the origin, as three.js BoxGeometry(width, height, depth).

A desc: every field may be omitted and takes its default; `{}` is valid.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `width` | `number` | `1` | ≥ 0 | `m` | — | Its extent along x. |
| `height` | `number` | `1` | ≥ 0 | `m` | — | Its extent along y. |
| `depth` | `number` | `1` | ≥ 0 | `m` | — | Its extent along z. |
| `uvRepeat` | `Vector2` | `{ x: 1, y: 1 }` | — | — | — | How many times a texture repeats across it, along u and v: its UVs run 0 to uvRepeat instead of 0 to 1 (three.js texture.repeat, here on the geometry; material textures sample with repeat wrapping). A ground grid every 10 m on a 1,600 m plane is uvRepeat 160 160. |

```rust
/// A box centred at the origin, as three.js BoxGeometry(width, height, depth).
#[og::desc]
pub struct BoxGeometryDesc {
    /// Its extent along x.
    #[og::default(1)]
    #[og::min(0)]
    #[og::unit(m)]
    pub width: f32,
    /// Its extent along y.
    #[og::default(1)]
    #[og::min(0)]
    #[og::unit(m)]
    pub height: f32,
    /// Its extent along z.
    #[og::default(1)]
    #[og::min(0)]
    #[og::unit(m)]
    pub depth: f32,
    /// How many times a texture repeats across it, along u and v: its UVs run 0 to uvRepeat instead of 0 to 1 (three.js texture.repeat, here on the geometry; material textures sample with repeat wrapping). A ground grid every 10 m on a 1,600 m plane is uvRepeat 160 160.
    #[og::default(1, 1)]
    pub uvRepeat: Vector2,
}
```

<sub>Module `render` line 3217</sub>
