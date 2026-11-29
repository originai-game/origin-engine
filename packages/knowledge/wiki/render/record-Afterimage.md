<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`render`](../render.md) · [index](../index.md)

<a id="record-Afterimage"></a>

### `og.Afterimage` (component)

Ghosts of the entity's og.Sprite: every `intervalTicks` ticks its pose (position, rotation, scale, frame, flips) is kept, and the last `count` are drawn behind it, fading from `opacity` to 0, tinted by color. A dash, a speed-up, a teleport. The history is world state (the og.sprite state block).

Token `og.Afterimage`, registered under the schema name `og.Afterimage`; its value type is `Afterimage`.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `count` | `number` | `4` | 0 … 16 | — | — | How many ghosts. |
| `intervalTicks` | `number` | `3` | ≥ 1 | `ticks` | — | Ticks between ghosts. |
| `opacity` | `number` | `0.5` | 0 … 1 | — | tunable | The newest ghost's alpha. |
| `color` | `Color` | `{ r: 1, g: 1, b: 1 }` | — | — | — | A linear tint (above 1 with additive, a glow). |
| `additive` | `boolean` | `false` | — | — | — | Add the ghosts instead of blending them. |
| `active` | `boolean` | `true` | — | — | — | Record new ghosts; false lets the existing ones fade out. |

```rust
/// Ghosts of the entity's og.Sprite: every `intervalTicks` ticks its pose (position, rotation, scale, frame, flips) is kept, and the last `count` are drawn behind it, fading from `opacity` to 0, tinted by color. A dash, a speed-up, a teleport. The history is world state (the og.sprite state block).
#[og::component]
pub struct Afterimage {
    /// How many ghosts.
    #[og::default(4)]
    #[og::min(0)]
    #[og::max(16)]
    pub count: u32,
    /// Ticks between ghosts.
    #[og::default(3)]
    #[og::min(1)]
    #[og::unit(ticks)]
    pub intervalTicks: u32,
    /// The newest ghost's alpha.
    #[og::default(0.5)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::tunable]
    pub opacity: f32,
    /// A linear tint (above 1 with additive, a glow).
    #[og::default(1, 1, 1)]
    pub color: Color,
    /// Add the ghosts instead of blending them.
    pub additive: bool,
    /// Record new ghosts; false lets the existing ones fade out.
    #[og::default(true)]
    pub active: bool,
}
```

<sub>Module `render` line 3103</sub>
