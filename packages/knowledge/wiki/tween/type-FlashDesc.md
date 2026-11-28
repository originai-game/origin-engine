<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`tween`](../tween.md) · [index](../index.md)

<a id="type-FlashDesc"></a>

### `FlashDesc` (desc struct)

A hit flash: the entity's og.Sprite (else og.Mesh, else og.Model) flashColor set and its flash faded from amount to 0.

A desc: every field may be omitted and takes its default; `{}` is valid.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `entity` | `Entity` | `0` | — | — | — | The entity. |
| `color` | `Color` | `{ r: 1, g: 1, b: 1 }` | — | — | — | The flash colour (white for a hit, red for damage taken). |
| `amount` | `number` | `1` | 0 … 1 | — | — | How far it starts towards the colour. |
| `duration` | `number` | `0.12` | ≥ 0 | `s` | — | Seconds to fade. |
| `ease` | `Ease` | `"power1.in"` | — | — | — | The fade's curve; power1.in holds the flash, then drops it. |

```rust
/// A hit flash: the entity's og.Sprite (else og.Mesh, else og.Model) flashColor set and its flash faded from amount to 0.
#[og::desc]
pub struct FlashDesc {
    /// The entity.
    pub entity: Entity,
    /// The flash colour (white for a hit, red for damage taken).
    #[og::default(1, 1, 1)]
    pub color: Color,
    /// How far it starts towards the colour.
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(1)]
    pub amount: f32,
    /// Seconds to fade.
    #[og::default(0.12)]
    #[og::min(0)]
    #[og::unit(s)]
    pub duration: f32,
    /// The fade's curve; power1.in holds the flash, then drops it.
    #[og::default(power1.in)]
    pub ease: Ease,
}
```

<sub>Module `tween` line 473</sub>
