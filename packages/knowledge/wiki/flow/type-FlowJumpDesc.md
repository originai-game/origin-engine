<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`flow`](../flow.md) · [index](../index.md)

<a id="type-FlowJumpDesc"></a>

### `FlowJumpDesc` (desc struct)

Jump a running flow to another node, optionally restoring story variables from a FlowCheckpoint (og.flow.jump).

A desc: every field may be omitted and takes its default; `{}` is valid.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `node` | `string` | `""` | — | — | — | The flow node title to jump to. |
| `vars` | `WireValue` | `null` | — | — | — | Optional story variables to apply before entering `node` (null/omitted keeps current variables). |

```rust
/// Jump a running flow to another node, optionally restoring story variables from a FlowCheckpoint (og.flow.jump).
#[og::desc]
pub struct FlowJumpDesc {
    /// The flow node title to jump to.
    pub node: String,
    /// Optional story variables to apply before entering `node` (null/omitted keeps current variables).
    pub vars: WireValue,
}
```

<sub>Module `flow` line 289</sub>
