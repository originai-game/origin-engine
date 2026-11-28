<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`flow`](../flow.md) · [index](../index.md)

<a id="type-FlowGestureDesc"></a>

### `FlowGestureDesc` (desc struct)

A deterministic touch or pointer gesture fed into active swipe/drag QTEs (og.flow.gesture).

A desc: every field may be omitted and takes its default; `{}` is valid.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `kind` | `string` | `""` | — | — | — | `swipe` or `drag`. |
| `direction` | `string` | `""` | — | — | — | `up`, `down`, `left`, or `right`. |
| `progress` | `number` | `0` | — | `ratio` | — | For `drag`: 0 to 1 completion progress (1 completes); ignored for `swipe`. |

```rust
/// A deterministic touch or pointer gesture fed into active swipe/drag QTEs (og.flow.gesture).
#[og::desc]
pub struct FlowGestureDesc {
    /// `swipe` or `drag`.
    pub kind: String,
    /// `up`, `down`, `left`, or `right`.
    pub direction: String,
    /// For `drag`: 0 to 1 completion progress (1 completes); ignored for `swipe`.
    #[og::unit(ratio)]
    pub progress: f32,
}
```

<sub>Module `flow` line 241</sub>
