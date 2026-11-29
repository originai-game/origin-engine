<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`hosttransport`](../hosttransport.md) · [index](../index.md)

<a id="type-SharedHostInfo"></a>

### `SharedHostInfo` (struct)

What carries shared-world sessions here.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `host` | `string` | `""` | — | — | — | Provider name, or `none`. |

```rust
/// What carries shared-world sessions here.
pub struct SharedHostInfo {
    /// Provider name, or `none`.
    pub host: String,
}
```

<sub>Module `hosttransport` line 179</sub>
