<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`input`](../input.md) · [index](../index.md)

<a id="type-CaptureState"></a>

### `CaptureState` (struct)

Where a capture is: waiting, done with the control it took, or cancelled.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `active` | `boolean` | `false` | — | — | — | It waits for input. |
| `done` | `boolean` | `false` | — | — | — | It took a control: apply it with og.input.applyCapture (or show the conflicts first). |
| `cancelled` | `boolean` | `false` | — | — | — | The player cancelled it, or it timed out. |
| `action` | `string` | `""` | — | — | — | The action. |
| `slot` | `number` | `0` | — | — | — | The slot. |
| `part` | `string` | `""` | — | — | — | The part. |
| `control` | `string` | `""` | — | — | — | The control it took. |
| `binding` | `InputBinding` | `{}` | — | — | — | The slot's binding with that control in it. |
| `conflicts` | `readonly BindingConflict[]` | `[]` | — | — | — | What applying it would share a control with. |

```rust
/// Where a capture is: waiting, done with the control it took, or cancelled.
pub struct CaptureState {
    /// It waits for input.
    pub active: bool,
    /// It took a control: apply it with og.input.applyCapture (or show the conflicts first).
    pub done: bool,
    /// The player cancelled it, or it timed out.
    pub cancelled: bool,
    /// The action.
    pub action: String,
    /// The slot.
    pub slot: u32,
    /// The part.
    pub part: String,
    /// The control it took.
    pub control: String,
    /// The slot's binding with that control in it.
    pub binding: InputBinding,
    /// What applying it would share a control with.
    pub conflicts: List<BindingConflict>,
}
```

<sub>Module `input` line 273</sub>
