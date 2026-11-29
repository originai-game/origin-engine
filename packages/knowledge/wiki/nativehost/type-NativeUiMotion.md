<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`nativehost`](../nativehost.md) · [index](../index.md)

<a id="type-NativeUiMotion"></a>

### `NativeUiMotion` (struct)

An element's visual-state groups, each a [group, state] pair.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `path` | `string` | `""` | — | — | — | Full element path. |
| `states` | `readonly (readonly string[])[]` | `[]` | — | — | — | Active visual states, each a group and state pair. |

```rust
/// An element's visual-state groups, each a [group, state] pair.
pub struct NativeUiMotion {
    /// Full element path.
    pub path: String,
    /// Active visual states, each a group and state pair.
    pub states: List<List<String>>,
}
```

<sub>Module `nativehost` line 228</sub>
