<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`probe`](../probe.md) · [index](../index.md)

<a id="type-UiCandidate"></a>

### `UiCandidate` (struct)

A node a selector could mean, when it named none or several.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `ref` | `string` | `""` | — | — | — | Its ref. |
| `role` | `string` | `""` | — | — | — | Its role. |
| `name` | `string` | `""` | — | — | — | Its name. |

```rust
/// A node a selector could mean, when it named none or several.
pub struct UiCandidate {
    /// Its ref.
    pub r#ref: String,
    /// Its role.
    pub role: String,
    /// Its name.
    pub name: String,
}
```

<sub>Module `probe` line 261</sub>
