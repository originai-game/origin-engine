<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`input`](../input.md) · [index](../index.md)

<a id="type-ConflictPolicy"></a>

### `ConflictPolicy` (enum)

What a rebinding does with a control another action holds.

A string: one of the variants below. The zero value is `"refuse"`.

| Variant | Doc |
|---|---|
| `"refuse"` | Change nothing and answer the conflicts (a controls screen asks the player). |
| `"swap"` | The other action takes what this slot had. |
| `"replace"` | The other action loses the control (its slot is left unbound). |
| `"allow"` | Bind it anyway: both actions read it. |

```rust
/// What a rebinding does with a control another action holds.
pub enum ConflictPolicy {
    /// Change nothing and answer the conflicts (a controls screen asks the player).
    refuse,
    /// The other action takes what this slot had.
    swap,
    /// The other action loses the control (its slot is left unbound).
    replace,
    /// Bind it anyway: both actions read it.
    allow,
}
```

<sub>Module `input` line 209</sub>
