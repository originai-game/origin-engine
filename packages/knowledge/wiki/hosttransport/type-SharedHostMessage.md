<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`hosttransport`](../hosttransport.md) · [index](../index.md)

<a id="type-SharedHostMessage"></a>

### `SharedHostMessage` (struct)

One binary shared-world protocol message.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `bytes` | `Uint8Array` | — | — | — | — | Raw protocol bytes, never base64 on the ABI. |

```rust
/// One binary shared-world protocol message.
pub struct SharedHostMessage {
    /// Raw protocol bytes, never base64 on the ABI.
    pub bytes: Uint8Array,
}
```

<sub>Module `hosttransport` line 162</sub>
