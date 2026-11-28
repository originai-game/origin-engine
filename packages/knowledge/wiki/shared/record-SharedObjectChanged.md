<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`shared`](../shared.md) · [index](../index.md)

<a id="record-SharedObjectChanged"></a>

### `og.SharedObjectChanged` (event)

A shared object came into sight or changed: its og.SharedObject entity holds the new state from this tick.

Token `og.SharedObjectChanged`, registered under the schema name `og.SharedObjectChanged`; its value type is `SharedObjectChanged`.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `entity` | `Entity` | `0` | — | — | — | Its og.SharedObject entity. |
| `key` | `string` | `""` | — | — | — | Its key (at most 63 bytes). |
| `version` | `number` | `0` | — | — | — | Its version now. |

```rust
/// A shared object came into sight or changed: its og.SharedObject entity holds the new state from this tick.
#[og::event]
pub struct SharedObjectChanged {
    /// Its og.SharedObject entity.
    pub entity: Entity,
    /// Its key (at most 63 bytes).
    pub key: String,
    /// Its version now.
    pub version: u32,
}
```

<sub>Module `shared` line 142</sub>
