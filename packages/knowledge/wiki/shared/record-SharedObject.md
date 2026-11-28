<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`shared`](../shared.md) · [index](../index.md)

<a id="record-SharedObject"></a>

### `og.SharedObject` (component)

A shared object near this visitor, written by the engine: an entity with an og.Transform and the game's object component (og.shared.shape), spawned when the object comes into sight, rewritten when anyone changes it (og.shared.put), despawned when it leaves sight or is removed. The server owns it: change it with og.shared.put and og.shared.remove, never by writing the entity. Its key: og.shared.object.

Also known as: networked object, replicated object, door state online, persistent world object, server-owned entity

Token `og.SharedObject`, registered under the schema name `og.SharedObject`; its value type is `SharedObject`.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `version` | `number` | `0` | — | — | read only | Its version: 1 when created, one more each change. |

```rust
/// A shared object near this visitor, written by the engine: an entity with an og.Transform and the game's object component (og.shared.shape), spawned when the object comes into sight, rewritten when anyone changes it (og.shared.put), despawned when it leaves sight or is removed. The server owns it: change it with og.shared.put and og.shared.remove, never by writing the entity. Its key: og.shared.object.
#[og::aliases(
    "networked object, replicated object, door state online, persistent world object, server-owned entity"
)]
#[og::component]
pub struct SharedObject {
    /// Its version: 1 when created, one more each change.
    #[og::readonly]
    pub version: u32,
}
```

<sub>Module `shared` line 84</sub>
