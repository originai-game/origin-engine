<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`hosttransport`](../hosttransport.md) · [index](../index.md)

<a id="type-SharedHostClosed"></a>

### `SharedHostClosed` (struct)

A shared-world connection was lost.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `reason` | `string` | `""` | — | — | — | Human-readable reason. |

```rust
/// A shared-world connection was lost.
pub struct SharedHostClosed {
    /// Human-readable reason.
    pub reason: String,
}
```

<sub>Module `hosttransport` line 193</sub>
