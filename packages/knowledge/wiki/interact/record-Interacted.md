<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`interact`](../interact.md) · [index](../index.md)

<a id="record-Interacted"></a>

### `og.Interacted` (event)

An og.Interactor used an og.Interactable: sent by og.systems.interact the tick it was pressed, or the tick its hold was complete, before the door, toggle or grab it carries changes.

Also known as: on interact, used, interaction event, picked up, lever pulled

Token `og.Interacted`, registered under the schema name `og.Interacted`; its value type is `Interacted`.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `interactor` | `Entity` | `0` | — | — | — | The og.Interactor. |
| `target` | `Entity` | `0` | — | — | — | The og.Interactable. |

```rust
/// An og.Interactor used an og.Interactable: sent by og.systems.interact the tick it was pressed, or the tick its hold was complete, before the door, toggle or grab it carries changes.
#[og::aliases("on interact, used, interaction event, picked up, lever pulled")]
#[og::event]
pub struct Interacted {
    /// The og.Interactor.
    pub interactor: Entity,
    /// The og.Interactable.
    pub target: Entity,
}
```

<sub>Module `interact` line 74</sub>
