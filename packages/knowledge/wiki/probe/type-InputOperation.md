<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`probe`](../probe.md) · [index](../index.md)

<a id="type-InputOperation"></a>

### `InputOperation` (struct)

The input operation's payload.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `event` | `InjectedInput` | — | — | — | — | The event. |

```rust
/// The input operation's payload.
pub struct InputOperation {
    /// The event.
    pub event: InjectedInput,
}
```

<sub>Module `probe` line 158</sub>
