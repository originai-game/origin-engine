<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`abilities`](../abilities.md) · [index](../index.md)

<a id="record-Status"></a>

### `og.Status` (component)

An effect on a target, its parent (og.Parent): spawned there to apply it. og.systems.abilities merges same-kind statuses by `stacking`, emits og.StatusTicked every `periodTicks` moving ticks when set, and despawns it (and its modifiers) when `ticks` runs out.

Also known as: status effect, buff, debuff, poison, burn, slow, haste, stun, shield, damage over time, aura

Token `og.Status`, registered under the schema name `og.Status`; its value type is `Status`.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `kind` | `string` | `""` | — | — | `str(32)`: at most 32 bytes of UTF-8 | Which statuses on one target are one effect; empty never merges. |
| `stacking` | `StatusStacking` | `"refresh"` | — | — | — | What one of the same kind applied after it does. |
| `ticks` | `number` | `0` | ≥ 0 | `ticks` | tunable | Ticks left; 0 lasts until it is despawned. |
| `stacks` | `number` | `0` | — | — | — | How many stacks it holds: each of its modifiers counts this many times; 0 changes nothing. |
| `maxStacks` | `number` | `0` | ≥ 0 | — | tunable | The most stacks `stack` adds up to; 0 adds none. |
| `strength` | `number` | `0` | — | — | — | What `strongest` compares. |
| `periodTicks` | `number` | `0` | ≥ 0 | `ticks` | tunable | Moving ticks between og.StatusTicked events; 0 emits none. |
| `periodElapsedTicks` | `number` | `0` | — | `ticks` | read only | Written: moving ticks elapsed towards the next og.StatusTicked. |
| `applied` | `boolean` | `false` | — | — | read only | Written: it has been merged (or found alone) on its target. |

```rust
/// An effect on a target, its parent (og.Parent): spawned there to apply it. og.systems.abilities merges same-kind statuses by `stacking`, emits og.StatusTicked every `periodTicks` moving ticks when set, and despawns it (and its modifiers) when `ticks` runs out.
#[og::aliases(
    "status effect, buff, debuff, poison, burn, slow, haste, stun, shield, damage over time, aura"
)]
#[og::component]
pub struct Status {
    /// Which statuses on one target are one effect; empty never merges.
    pub kind: str<32>,
    /// What one of the same kind applied after it does.
    pub stacking: StatusStacking,
    /// Ticks left; 0 lasts until it is despawned.
    #[og::min(0)]
    #[og::unit(ticks)]
    #[og::tunable]
    pub ticks: u32,
    /// How many stacks it holds: each of its modifiers counts this many times; 0 changes nothing.
    pub stacks: u32,
    /// The most stacks `stack` adds up to; 0 adds none.
    #[og::min(0)]
    #[og::tunable]
    pub maxStacks: u32,
    /// What `strongest` compares.
    pub strength: f32,
    /// Moving ticks between og.StatusTicked events; 0 emits none.
    #[og::min(0)]
    #[og::unit(ticks)]
    #[og::tunable]
    pub periodTicks: u32,
    /// Written: moving ticks elapsed towards the next og.StatusTicked.
    #[og::unit(ticks)]
    #[og::readonly]
    pub periodElapsedTicks: u32,
    /// Written: it has been merged (or found alone) on its target.
    #[og::readonly]
    pub applied: bool,
}
```

<sub>Module `abilities` line 111</sub>
