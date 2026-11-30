<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`game`](../game.md) · [index](../index.md)

<a id="type-ResourceLayout"></a>

### `ResourceLayout` (struct)

Packed resource metadata returned to a host's typed resource reader.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `epoch` | `number` | `0` | — | — | — | Live layout mutation counter used to invalidate cached views. |
| `size` | `number` | `0` | — | — | — | Packed resource size in bytes. |
| `fields` | `readonly PackedLayoutField[]` | `[]` | — | — | — | Stored fields and their byte positions. |

```rust
/// Packed resource metadata returned to a host's typed resource reader.
pub struct ResourceLayout {
    /// Live layout mutation counter used to invalidate cached views.
    pub epoch: u32,
    /// Packed resource size in bytes.
    pub size: u32,
    /// Stored fields and their byte positions.
    pub fields: List<PackedLayoutField>,
}
```

<sub>Module `game` line 632</sub>
