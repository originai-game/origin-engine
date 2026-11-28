<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`input`](../input.md) · [index](../index.md)

<a id="type-RebindDesc"></a>

### `RebindDesc` (desc struct)

A player's rebinding of one slot of an action.

A desc: every field may be omitted and takes its default; `{}` is valid.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `action` | `string` | `""` | — | — | — | The action. |
| `slot` | `number` | `0` | — | — | — | Which binding: 0 the first; one past the last adds one. |
| `part` | `string` | `""` | — | — | — | A composite's part to change (`up`, `down`, `left`, `right`, `negative`, `positive`); empty sets the whole binding. |
| `binding` | `InputBinding` | `{}` | — | — | — | The new binding; for a part, its control is the part's. |
| `policy` | `ConflictPolicy` | `"refuse"` | — | — | — | What to do with a control another action holds. |

```rust
/// A player's rebinding of one slot of an action.
#[og::desc]
pub struct RebindDesc {
    /// The action.
    pub action: String,
    /// Which binding: 0 the first; one past the last adds one.
    pub slot: u32,
    /// A composite's part to change (`up`, `down`, `left`, `right`, `negative`, `positive`); empty sets the whole binding.
    pub part: String,
    /// The new binding; for a part, its control is the part's.
    pub binding: InputBinding,
    /// What to do with a control another action holds.
    pub policy: ConflictPolicy,
}
```

<sub>Module `input` line 221</sub>
