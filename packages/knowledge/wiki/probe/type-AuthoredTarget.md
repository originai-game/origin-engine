<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`probe`](../probe.md) · [index](../index.md)

<a id="type-AuthoredTarget"></a>

### `AuthoredTarget` (struct)

A development source-edit target accepted by og set and Stage. Inherited fields resolve to their defining source; computed declarations refuse edits with their location.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `scene` | `string` | `""` | — | — | — | Canonical scene or prefab content ID. |
| `entity` | `string` | `""` | — | — | — | Expanded entity path accepted by og set within that declaration. Pass it unchanged; it is not a runtime probe ID. |
| `component` | `string` | `""` | — | — | — | Authored component name. |
| `field` | `string` | `""` | — | — | — | Authored field name. |

```rust
/// A development source-edit target accepted by og set and Stage. Inherited fields resolve to their defining source; computed declarations refuse edits with their location.
pub struct AuthoredTarget {
    /// Canonical scene or prefab content ID.
    pub scene: String,
    /// Expanded entity path accepted by og set within that declaration. Pass it unchanged; it is not a runtime probe ID.
    pub entity: String,
    /// Authored component name.
    pub component: String,
    /// Authored field name.
    pub field: String,
}
```

<sub>Module `probe` line 64</sub>
