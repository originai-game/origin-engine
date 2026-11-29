<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`probe`](../probe.md) · [index](../index.md)

<a id="type-ProbeOperation"></a>

### `ProbeOperation` (union)

One operation of a probe program, which runs in one evaluation so a scripted segment costs one round trip.

Tagged by `op`.

| Case | Payload | Doc |
|---|---|---|
| `op: "advance"` | [`AdvanceOperation`](../probe/type-AdvanceOperation.md#type-AdvanceOperation) | Take fixed steps; answers the tick. |
| `op: "input"` | [`InputOperation`](../probe/type-InputOperation.md#type-InputOperation) | Inject an event; answers true. |
| `op: "pause"` | — | Hold the clock; answers true. |
| `op: "resume"` | — | Release the clock; answers true. |
| `op: "read"` | — | Read the state; answers `{ tick, state }`. |
| `op: "pick"` | [`PickOperation`](../probe/type-PickOperation.md#type-PickOperation) | Pick a point; answers its result or null. |
| `op: "entity"` | [`EntityOperation`](../probe/type-EntityOperation.md#type-EntityOperation) | Read an entity's parameters; null is a refusal. |
| `op: "expect"` | [`ExpectOperation`](../probe/type-ExpectOperation.md#type-ExpectOperation) | Evaluate an expectation; answers its ExpectResult, failed or not (a malformed one is a refusal). |
| `op: "describe"` | — | Describe the frame; answers its Description. |
| `op: "ui"` | [`UiOperation`](../probe/type-UiOperation.md#type-UiOperation) | The semantic UI tree; answers its UiTreeResult (null without a UI). |
| `op: "ui_act"` | [`UiActDesc`](../probe/type-UiActDesc.md#type-UiActDesc) | Act on a UI node; answers its UiActResult. A refused act answers why and stops the program there. |

```rust
/// One operation of a probe program, which runs in one evaluation so a scripted segment costs one round trip.
#[og::union(tag = "op")]
pub enum ProbeOperation {
    /// Take fixed steps; answers the tick.
    advance(AdvanceOperation),
    /// Inject an event; answers true.
    input(InputOperation),
    /// Hold the clock; answers true.
    pause,
    /// Release the clock; answers true.
    resume,
    /// Read the state; answers `{ tick, state }`.
    read,
    /// Pick a point; answers its result or null.
    pick(PickOperation),
    /// Read an entity's parameters; null is a refusal.
    entity(EntityOperation),
    /// Evaluate an expectation; answers its ExpectResult, failed or not (a malformed one is a refusal).
    expect(ExpectOperation),
    /// Describe the frame; answers its Description.
    describe,
    /// The semantic UI tree; answers its UiTreeResult (null without a UI).
    ui(UiOperation),
    /// Act on a UI node; answers its UiActResult. A refused act answers why and stops the program there.
    ui_act(UiActDesc),
}
```

<sub>Module `probe` line 184</sub>
