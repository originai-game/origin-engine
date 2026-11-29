<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`probe`](../probe.md) · [index](../index.md)

<a id="type-RunEvent"></a>

### `RunEvent` (struct)

One thing that happened in a run, at its tick.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `tick` | `number` | `0` | — | — | — | The tick it happened at (og.Time.tick). |
| `kind` | `string` | `""` | — | — | — | `input` (an event through the probe's input), `step` (a command channel step that ran), `screen` (the UI's screen stack changed), `assertion` (an assertion site's first firing, an each-bucket's first holding or a first violation) or `expect` (an expectation evaluated). |
| `what` | `string` | `""` | — | — | — | A line a reader skims: `pointer down 320,180`, `tap:Play`, `title > shop`, `violation hp-positive`, `fail state:started==true`. |
| `detail` | `WireValue` | `null` | — | — | — | The whole of it: the input event, the step's action and args, the screens before and after, the assertion event, the ExpectResult. |

```rust
/// One thing that happened in a run, at its tick.
pub struct RunEvent {
    /// The tick it happened at (og.Time.tick).
    pub tick: u32,
    /// `input` (an event through the probe's input), `step` (a command channel step that ran), `screen` (the UI's screen stack changed), `assertion` (an assertion site's first firing, an each-bucket's first holding or a first violation) or `expect` (an expectation evaluated).
    pub kind: String,
    /// A line a reader skims: `pointer down 320,180`, `tap:Play`, `title > shop`, `violation hp-positive`, `fail state:started==true`.
    pub what: String,
    /// The whole of it: the input event, the step's action and args, the screens before and after, the assertion event, the ExpectResult.
    pub detail: WireValue,
}
```

<sub>Module `probe` line 561</sub>
