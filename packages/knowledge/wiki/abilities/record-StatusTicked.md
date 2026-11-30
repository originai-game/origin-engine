<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`abilities`](../abilities.md) · [index](../index.md)

<a id="record-StatusTicked"></a>

### `og.StatusTicked` (event)

A periodic og.Status ticked (`periodTicks > 0`): sent by og.systems.abilities each time `periodTicks` moving ticks elapse.

Also known as: status tick, DoT tick, HoT tick, poison tick, burn tick, regen tick

Token `og.StatusTicked`, registered under the schema name `og.StatusTicked`; its value type is `StatusTicked`.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `status` | `Entity` | `0` | — | — | — | The og.Status entity. |
| `target` | `Entity` | `0` | — | — | — | Its target (og.Parent entity, or 0). |
| `kind` | `string` | `""` | — | — | — | The status's kind. |
| `stacks` | `number` | `0` | — | — | — | Current stacks on the status. |
| `strength` | `number` | `0` | — | — | — | The status's strength. |

```rust
/// A periodic og.Status ticked (`periodTicks > 0`): sent by og.systems.abilities each time `periodTicks` moving ticks elapse.
#[og::aliases("status tick, DoT tick, HoT tick, poison tick, burn tick, regen tick")]
#[og::event]
pub struct StatusTicked {
    /// The og.Status entity.
    pub status: Entity,
    /// Its target (og.Parent entity, or 0).
    pub target: Entity,
    /// The status's kind.
    pub kind: String,
    /// Current stacks on the status.
    pub stacks: u32,
    /// The status's strength.
    pub strength: f32,
}
```

<sub>Module `abilities` line 148</sub>
