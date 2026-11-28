<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`interact`](../interact.md) · [index](../index.md)

<a id="record-Interactable"></a>

### `og.Interactable` (component)

Something an og.Interactor can focus and use: found by og.play.candidates at its entity's position. With `holdTicks` the action must be held on it that long (a door to force, a body to search); released sooner, nothing happens.

Also known as: usable, interaction target, use prompt target, press E to interact, pickup, Unity interactable, Godot interactable area

Token `og.Interactable`, registered under the schema name `og.Interactable`; its value type is `Interactable`.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `priority` | `number` | `0` | — | — | — | Ranks it under InteractRule.priority: the highest is focused first. |
| `holdTicks` | `number` | `0` | ≥ 0 | `ticks` | tunable | Ticks the action is held on it before it is used; 0 uses it on the press. |
| `disabled` | `boolean` | `false` | — | — | — | Never focused (a locked door, a lever used up). |

```rust
/// Something an og.Interactor can focus and use: found by og.play.candidates at its entity's position. With `holdTicks` the action must be held on it that long (a door to force, a body to search); released sooner, nothing happens.
#[og::aliases(
    "usable, interaction target, use prompt target, press E to interact, pickup, Unity interactable, Godot interactable area"
)]
#[og::component]
pub struct Interactable {
    /// Ranks it under InteractRule.priority: the highest is focused first.
    pub priority: u32,
    /// Ticks the action is held on it before it is used; 0 uses it on the press.
    #[og::min(0)]
    #[og::unit(ticks)]
    #[og::tunable]
    pub holdTicks: u32,
    /// Never focused (a locked door, a lever used up).
    pub disabled: bool,
}
```

<sub>Module `interact` line 18</sub>
