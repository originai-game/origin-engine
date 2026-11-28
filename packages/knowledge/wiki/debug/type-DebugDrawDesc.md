<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`debug`](../debug.md) · [index](../index.md)

<a id="type-DebugDrawDesc"></a>

### `DebugDrawDesc` (desc struct)

How a debug shape looks and how long it lasts.

A desc: every field may be omitted and takes its default; `{}` is valid.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `color` | `Color` | `{ r: 1, g: 1, b: 0 }` | — | — | — | The linear colour. |
| `width` | `number` | `2` | ≥ 0 | — | — | Line width in CSS pixels. |
| `ticks` | `number` | `0` | — | `ticks` | — | How many ticks after this one it stays; 0 is this frame only (draw it every tick it should show). |
| `quaternion` | `Quaternion` | `{ x: 0, y: 0, z: 0, w: 1 }` | — | — | — | The shape's rotation: a box's or a sphere's circles', the axes' frame. |

```rust
/// How a debug shape looks and how long it lasts.
#[og::desc]
pub struct DebugDrawDesc {
    /// The linear colour.
    #[og::default(1, 1, 0)]
    pub color: Color,
    /// Line width in CSS pixels.
    #[og::default(2)]
    #[og::min(0)]
    pub width: f32,
    /// How many ticks after this one it stays; 0 is this frame only (draw it every tick it should show).
    #[og::unit(ticks)]
    pub ticks: u32,
    /// The shape's rotation: a box's or a sphere's circles', the axes' frame.
    pub quaternion: Quaternion,
}
```

<sub>Module `debug` line 5</sub>
