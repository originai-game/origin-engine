<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`ui`](../ui.md) · [index](../index.md)

<a id="type-UiSounds"></a>

### `UiSounds` (desc struct)

Sounds the UI plays through og-audio (the ui bus) on its events; null is silent.

A desc: every field may be omitted and takes its default; `{}` is valid.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `hover` | `Sound \| null` | `null` | — | — | — | The pointer reaches a control, or keyboard or gamepad focus moves to one. |
| `press` | `Sound \| null` | `null` | — | — | — | A control is pressed: by the pointer, Enter, Space or the gamepad's A. |
| `open` | `Sound \| null` | `null` | — | — | — | A dialog opens. |
| `close` | `Sound \| null` | `null` | — | — | — | A dialog closes. |
| `success` | `Sound \| null` | `null` | — | — | — | A success toast. |
| `error` | `Sound \| null` | `null` | — | — | — | A refused press or a danger toast. |

```rust
/// Sounds the UI plays through og-audio (the ui bus) on its events; null is silent.
#[og::desc]
pub struct UiSounds {
    /// The pointer reaches a control, or keyboard or gamepad focus moves to one.
    pub hover: Option<Sound>,
    /// A control is pressed: by the pointer, Enter, Space or the gamepad's A.
    pub press: Option<Sound>,
    /// A dialog opens.
    pub open: Option<Sound>,
    /// A dialog closes.
    pub close: Option<Sound>,
    /// A success toast.
    pub success: Option<Sound>,
    /// A refused press or a danger toast.
    pub error: Option<Sound>,
}
```

<sub>Module `ui` line 168</sub>
