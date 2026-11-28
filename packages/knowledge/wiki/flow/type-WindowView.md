<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`flow`](../flow.md) · [index](../index.md)

<a id="type-WindowView"></a>

### `WindowView` (struct)

A segment's choice window.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `ticksLeft` | `number` | `0` | — | — | — | Ticks until it locks (flow.lock). |
| `ticksTotal` | `number` | `0` | — | — | — | Ticks from flow.open to flow.lock. |
| `defaultChoice` | `number` | `0` | — | — | — | The ChoiceView.index taken when nothing was chosen (`#default`, else the first enabled). |
| `pending` | `number \| null` | `null` | — | — | — | The choice taken so far. |
| `locked` | `boolean` | `false` | — | — | — | Past flow.lock: choosing is over; the cut takes pending, else the default. |
| `held` | `boolean` | `false` | — | — | — | The segment holds (flow.hold) or loops (flow.loopStart..flow.loopEnd): the window never locks, and a choice cuts at once (or breaks the loop). |

```rust
/// A segment's choice window.
pub struct WindowView {
    /// Ticks until it locks (flow.lock).
    pub ticksLeft: u32,
    /// Ticks from flow.open to flow.lock.
    pub ticksTotal: u32,
    /// The ChoiceView.index taken when nothing was chosen (`#default`, else the first enabled).
    pub defaultChoice: u32,
    /// The choice taken so far.
    pub pending: Option<u32>,
    /// Past flow.lock: choosing is over; the cut takes pending, else the default.
    pub locked: bool,
    /// The segment holds (flow.hold) or loops (flow.loopStart..flow.loopEnd): the window never locks, and a choice cuts at once (or breaks the loop).
    pub held: bool,
}
```

<sub>Module `flow` line 102</sub>
