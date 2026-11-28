<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`probe`](../probe.md) · [index](../index.md)

<a id="type-DrawnDump"></a>

### `DrawnDump` (struct)

What the main camera's cull kept of the last frame drawn (dump_drawn, as Visibility): every entity with something to draw, in entity order.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `tick` | `number` | `0` | — | — | — | The tick. |
| `drawn` | `number` | `0` | — | — | — | Entities drawn (drawn or hlod). |
| `notDrawn` | `number` | `0` | — | — | — | Entities not drawn (untracked ones are neither). |
| `entities` | `readonly DrawnEntity[]` | `[]` | — | — | — | The entities. |

```rust
/// What the main camera's cull kept of the last frame drawn (dump_drawn, as Visibility): every entity with something to draw, in entity order.
pub struct DrawnDump {
    /// The tick.
    pub tick: u32,
    /// Entities drawn (drawn or hlod).
    pub drawn: u32,
    /// Entities not drawn (untracked ones are neither).
    pub notDrawn: u32,
    /// The entities.
    pub entities: List<DrawnEntity>,
}
```

<sub>Module `probe` line 707</sub>
