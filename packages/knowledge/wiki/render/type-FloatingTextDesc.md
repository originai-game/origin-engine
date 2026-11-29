<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`render`](../render.md) · [index](../index.md)

<a id="type-FloatingTextDesc"></a>

### `FloatingTextDesc` (desc struct)

A damage number or pickup text that pops at a point, rises, spreads and fades by itself (no per-tick submission). Deterministic: its drift comes from the tick and its order, and it is world state (the og.sprite state block).

A desc: every field may be omitted and takes its default; `{}` is valid.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `text` | `string` | `""` | — | — | — | The text, such as `-12` or `+1 key`. |
| `position` | `Vector3` | `{ x: 0, y: 0, z: 0 }` | — | `m` | — | Where it appears (above a hit, usually). |
| `font` | `Font \| null` | `null` | — | — | — | The font; null uses the UI's body font. |
| `size` | `number` | `0.5` | ≥ 0 | `m` | — | The em size in world units. |
| `color` | `Color` | `{ r: 1, g: 1, b: 1 }` | — | — | — | The linear fill colour. |
| `outline` | `number` | `0.6` | 0 … 1 | — | — | The outline's width as a fraction of the font's distance range (0 none). |
| `outlineColor` | `Color` | `{ r: 0.02, g: 0.02, b: 0.03 }` | — | — | — | The outline's linear colour. |
| `rise` | `number` | `1` | — | `m` | — | How far it climbs over its life. |
| `spread` | `number` | `0.3` | ≥ 0 | `m` | — | The largest sideways drift, left or right. |
| `lifetime` | `number` | `0.8` | ≥ 0.05 | `s` | — | How long it shows. |
| `fade` | `number` | `0.4` | 0 … 1 | `ratio` | — | The last part of its life it fades over. |
| `pop` | `number` | `0.4` | ≥ 0 | — | — | How much bigger it starts, settling to its size in the first fifth of its life. |
| `crit` | `boolean` | `false` | — | — | — | A critical hit: critScale times bigger, a stronger pop. |
| `critScale` | `number` | `1.6` | ≥ 1 | — | — | The size of a crit. |
| `layer` | `number` | `100` | — | — | — | The sprite layer (above the action). |
| `facing` | `SpriteFacing` | `"none"` | — | — | — | A billboard (TextDesc.facing): none keeps the text in the world's xy plane, as for a 2D game; camera or cameraY turns it towards each camera that draws it, for damage numbers over a 3D scene. |

```rust
/// A damage number or pickup text that pops at a point, rises, spreads and fades by itself (no per-tick submission). Deterministic: its drift comes from the tick and its order, and it is world state (the og.sprite state block).
#[og::desc]
pub struct FloatingTextDesc {
    /// The text, such as `-12` or `+1 key`.
    pub text: String,
    /// Where it appears (above a hit, usually).
    #[og::unit(m)]
    pub position: Vector3,
    /// The font; null uses the UI's body font.
    pub font: Option<Font>,
    /// The em size in world units.
    #[og::default(0.5)]
    #[og::min(0)]
    #[og::unit(m)]
    pub size: f32,
    /// The linear fill colour.
    #[og::default(1, 1, 1)]
    pub color: Color,
    /// The outline's width as a fraction of the font's distance range (0 none).
    #[og::default(0.6)]
    #[og::min(0)]
    #[og::max(1)]
    pub outline: f32,
    /// The outline's linear colour.
    #[og::default(0.02, 0.02, 0.03)]
    pub outlineColor: Color,
    /// How far it climbs over its life.
    #[og::default(1)]
    #[og::unit(m)]
    pub rise: f32,
    /// The largest sideways drift, left or right.
    #[og::default(0.3)]
    #[og::min(0)]
    #[og::unit(m)]
    pub spread: f32,
    /// How long it shows.
    #[og::default(0.8)]
    #[og::min(0.05)]
    #[og::unit(s)]
    pub lifetime: f32,
    /// The last part of its life it fades over.
    #[og::default(0.4)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub fade: f32,
    /// How much bigger it starts, settling to its size in the first fifth of its life.
    #[og::default(0.4)]
    #[og::min(0)]
    pub pop: f32,
    /// A critical hit: critScale times bigger, a stronger pop.
    pub crit: bool,
    /// The size of a crit.
    #[og::default(1.6)]
    #[og::min(1)]
    pub critScale: f32,
    /// The sprite layer (above the action).
    #[og::default(100)]
    pub layer: i32,
    /// A billboard (TextDesc.facing): none keeps the text in the world's xy plane, as for a 2D game; camera or cameraY turns it towards each camera that draws it, for damage numbers over a 3D scene.
    pub facing: SpriteFacing,
}
```

<sub>Module `render` line 3134</sub>
