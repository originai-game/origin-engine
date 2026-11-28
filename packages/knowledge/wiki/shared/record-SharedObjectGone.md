<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`shared`](../shared.md) · [index](../index.md)

<a id="record-SharedObjectGone"></a>

### `og.SharedObjectGone` (event)

A shared object left sight or was removed: its og.SharedObject entity was despawned this tick.

Token `og.SharedObjectGone`, registered under the schema name `og.SharedObjectGone`; its value type is `SharedObjectGone`.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `entity` | `Entity` | `0` | — | — | — | The entity it had. |
| `key` | `string` | `""` | — | — | — | Its key (at most 63 bytes). |

```rust
/// A shared object left sight or was removed: its og.SharedObject entity was despawned this tick.
#[og::event]
pub struct SharedObjectGone {
    /// The entity it had.
    pub entity: Entity,
    /// Its key (at most 63 bytes).
    pub key: String,
}
```

<sub>Module `shared` line 153</sub>
