<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`input`](../input.md) · [index](../index.md)

<a id="type-RebindAnswer"></a>

### `RebindAnswer` (struct)

What a rebinding did.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `applied` | `boolean` | `false` | — | — | — | The binding changed (false: refused over conflicts). |
| `conflicts` | `readonly BindingConflict[]` | `[]` | — | — | — | The bindings it shared a control with. |

```rust
/// What a rebinding did.
pub struct RebindAnswer {
    /// The binding changed (false: refused over conflicts).
    pub applied: bool,
    /// The bindings it shared a control with.
    pub conflicts: List<BindingConflict>,
}
```

<sub>Module `input` line 236</sub>
