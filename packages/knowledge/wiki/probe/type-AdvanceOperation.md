<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`probe`](../probe.md) · [index](../index.md)

<a id="type-AdvanceOperation"></a>

### `AdvanceOperation` (struct)

The advance operation's payload.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `steps` | `number` | `0` | — | — | — | Fixed steps to take. |

```rust
/// The advance operation's payload.
pub struct AdvanceOperation {
    /// Fixed steps to take.
    pub steps: u32,
}
```

<sub>Module `probe` line 152</sub>
