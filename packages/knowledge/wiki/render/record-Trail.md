<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`render`](../render.md) · [index](../index.md)

<a id="record-Trail"></a>

### `og.Trail` (component)

A streak behind the entity: its world positions over the last `lifetime` seconds as a camera-facing strip, from widthStart and color at the head to widthEnd and colorEnd at the tail.

Token `og.Trail`, registered under the schema name `og.Trail`; its value type is `Trail`.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `lifetime` | `number` | `0.4` | ≥ 0 | `s` | tunable | How long a position stays in the trail. |
| `minDistance` | `number` | `0.05` | ≥ 0 | `m` | — | A new point is kept when the head has moved this far. |
| `widthStart` | `number` | `0.15` | ≥ 0 | `m` | tunable | The width at the head. |
| `widthEnd` | `number` | `0` | ≥ 0 | `m` | — | The width at the tail. |
| `color` | `Color` | `{ r: 1, g: 1, b: 1 }` | — | — | — | The linear colour at the head; above 1 blooms. |
| `opacity` | `number` | `1` | 0 … 1 | — | — | The alpha at the head. |
| `colorEnd` | `Color` | `{ r: 1, g: 1, b: 1 }` | — | — | — | The linear colour at the tail. |
| `opacityEnd` | `number` | `0` | 0 … 1 | — | — | The alpha at the tail. |
| `texture` | `Texture` | `0` | — | — | — | A texture along the strip; 0 is solid. |
| `effect` | `EffectMaterial` | `0` | — | — | — | An effect material (og.load.effect) it is drawn with instead of its texture: scrolling, eroding and fresnel strips (a sword's slash). 0 none. |
| `uvTile` | `number` | `0` | ≥ 0 | `m` | — | The texture repeats every this many world units; 0 stretches it once over the length. |
| `blend` | `Blend` | `"additive"` | — | — | — | Additive (the default: a glowing streak) or alpha blended (smoke, tyre marks). |
| `layered` | `boolean` | `false` | — | — | — | Draw it in the 2D sprite order at `layer` (a sprite's trail over a tile background) instead of with the 3D scene. |
| `layer` | `number` | `0` | — | — | — | With layered: the sprite layer it is drawn in, before that layer's sprites. |

```rust
/// A streak behind the entity: its world positions over the last `lifetime` seconds as a camera-facing strip, from widthStart and color at the head to widthEnd and colorEnd at the tail.
#[og::component]
pub struct Trail {
    /// How long a position stays in the trail.
    #[og::default(0.4)]
    #[og::min(0)]
    #[og::unit(s)]
    #[og::tunable]
    pub lifetime: f32,
    /// A new point is kept when the head has moved this far.
    #[og::default(0.05)]
    #[og::min(0)]
    #[og::unit(m)]
    pub minDistance: f32,
    /// The width at the head.
    #[og::default(0.15)]
    #[og::min(0)]
    #[og::unit(m)]
    #[og::tunable]
    pub widthStart: f32,
    /// The width at the tail.
    #[og::min(0)]
    #[og::unit(m)]
    pub widthEnd: f32,
    /// The linear colour at the head; above 1 blooms.
    #[og::default(1, 1, 1)]
    pub color: Color,
    /// The alpha at the head.
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(1)]
    pub opacity: f32,
    /// The linear colour at the tail.
    #[og::default(1, 1, 1)]
    pub colorEnd: Color,
    /// The alpha at the tail.
    #[og::min(0)]
    #[og::max(1)]
    pub opacityEnd: f32,
    /// A texture along the strip; 0 is solid.
    pub texture: Texture,
    /// An effect material (og.load.effect) it is drawn with instead of its texture: scrolling, eroding and fresnel strips (a sword's slash). 0 none.
    pub effect: EffectMaterial,
    /// The texture repeats every this many world units; 0 stretches it once over the length.
    #[og::min(0)]
    #[og::unit(m)]
    pub uvTile: f32,
    /// Additive (the default: a glowing streak) or alpha blended (smoke, tyre marks).
    #[og::default(additive)]
    pub blend: Blend,
    /// Draw it in the 2D sprite order at `layer` (a sprite's trail over a tile background) instead of with the 3D scene.
    pub layered: bool,
    /// With layered: the sprite layer it is drawn in, before that layer's sprites.
    pub layer: i32,
}
```

<sub>Module `render` line 2608</sub>
