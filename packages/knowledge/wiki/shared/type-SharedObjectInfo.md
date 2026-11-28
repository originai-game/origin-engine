<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`shared`](../shared.md) · [index](../index.md)

<a id="type-SharedObjectInfo"></a>

### `SharedObjectInfo` (struct)

Which shared object an og.SharedObject entity is.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `key` | `string` | `""` | — | — | — | Its key. |
| `version` | `number` | `0` | — | — | — | Its version. |

```rust
/// Which shared object an og.SharedObject entity is.
pub struct SharedObjectInfo {
    /// Its key.
    pub key: String,
    /// Its version.
    pub version: u32,
}
```

<sub>Module `shared` line 185</sub>
