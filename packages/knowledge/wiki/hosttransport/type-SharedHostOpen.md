<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`hosttransport`](../hosttransport.md) · [index](../index.md)

<a id="type-SharedHostOpen"></a>

### `SharedHostOpen` (struct)

An opened shared-world connection.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `transport` | `string` | `""` | — | — | — | Transport name (`ws` or `wt`). |
| `token` | `string` | `""` | — | — | — | Provider credential, sent unchanged and never journaled. |

```rust
/// An opened shared-world connection.
pub struct SharedHostOpen {
    /// Transport name (`ws` or `wt`).
    pub transport: String,
    /// Provider credential, sent unchanged and never journaled.
    pub token: String,
}
```

<sub>Module `hosttransport` line 185</sub>
