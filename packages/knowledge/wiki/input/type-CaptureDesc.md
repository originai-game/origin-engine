<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`input`](../input.md) · [index](../index.md)

<a id="type-CaptureDesc"></a>

### `CaptureDesc` (desc struct)

A capture of the player's next input for a slot of an action: a controls screen's "press a key". From the next tick every action reads nothing until it ends; the control that went down for it moves no action until it is let go.

A desc: every field may be omitted and takes its default; `{}` is valid.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `action` | `string` | `""` | — | — | — | The action. |
| `slot` | `number` | `0` | — | — | — | Which binding: 0 the first; one past the last adds one. |
| `part` | `string` | `""` | — | — | — | A composite's part (`up` of WASD); empty: the whole binding (a two-axis action then takes a stick or the d-pad). |
| `accept` | `CaptureAccept` | `"any"` | — | — | — | The devices it takes. |
| `cancel` | `readonly string[]` | `[]` | — | — | — | Controls that cancel it (empty: `Escape` and `pad.back`). |
| `timeoutMs` | `number` | `0` | ≥ 0 | `ms` | — | It cancels itself after this long (0: never), counted in ticks. |

```rust
/// A capture of the player's next input for a slot of an action: a controls screen's "press a key". From the next tick every action reads nothing until it ends; the control that went down for it moves no action until it is let go.
#[og::desc]
pub struct CaptureDesc {
    /// The action.
    pub action: String,
    /// Which binding: 0 the first; one past the last adds one.
    pub slot: u32,
    /// A composite's part (`up` of WASD); empty: the whole binding (a two-axis action then takes a stick or the d-pad).
    pub part: String,
    /// The devices it takes.
    pub accept: CaptureAccept,
    /// Controls that cancel it (empty: `Escape` and `pad.back`).
    pub cancel: List<String>,
    /// It cancels itself after this long (0: never), counted in ticks.
    #[og::min(0)]
    #[og::unit(ms)]
    pub timeoutMs: f32,
}
```

<sub>Module `input` line 254</sub>
