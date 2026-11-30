<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`game`](../game.md) · [index](../index.md)

<a id="type-ComponentLayout"></a>

### `ComponentLayout` (struct)

Packed component metadata returned to a host's typed column reader.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `epoch` | `number` | `0` | — | — | — | Live layout mutation counter used to invalidate cached views. |
| `id` | `number` | `0` | — | — | — | This world's registered component id. |
| `size` | `number` | `0` | — | — | — | Packed component size in bytes per entity. |
| `fields` | `readonly PackedLayoutField[]` | `[]` | — | — | — | Fields sorted by name; each offset remains its packed position. |

```rust
/// Packed component metadata returned to a host's typed column reader.
pub struct ComponentLayout {
    /// Live layout mutation counter used to invalidate cached views.
    pub epoch: u32,
    /// This world's registered component id.
    pub id: u32,
    /// Packed component size in bytes per entity.
    pub size: u32,
    /// Fields sorted by name; each offset remains its packed position.
    pub fields: List<PackedLayoutField>,
}
```

<sub>Module `game` line 654</sub>
