<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`nav`](../nav.md) · [index](../index.md)

<a id="type-TilemapGridDesc"></a>

### `TilemapGridDesc` (desc struct)

A grid over a placed og.Tilemap: one cell per map cell, blocked where a collision layer has a solid tile.

A desc: every field may be omitted and takes its default; `{}` is valid.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `entity` | `Entity` | `0` | — | — | — | The entity with the og.Tilemap. |
| `layers` | `readonly string[]` | `[]` | — | — | — | The layers whose solid tiles block; empty: every collision layer. |
| `inflate` | `number` | `0` | ≤ 8 | — | — | Also block this many cells around each blocked one (wide agents). |

```rust
/// A grid over a placed og.Tilemap: one cell per map cell, blocked where a collision layer has a solid tile.
#[og::desc]
pub struct TilemapGridDesc {
    /// The entity with the og.Tilemap.
    pub entity: Entity,
    /// The layers whose solid tiles block; empty: every collision layer.
    pub layers: List<String>,
    /// Also block this many cells around each blocked one (wide agents).
    #[og::max(8)]
    pub inflate: u32,
}
```

<sub>Module `nav` line 420</sub>
