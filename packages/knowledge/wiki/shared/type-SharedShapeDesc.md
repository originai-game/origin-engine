<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`shared`](../shared.md) · [index](../index.md)

<a id="type-SharedShapeDesc"></a>

### `SharedShapeDesc` (desc struct)

What the game shares besides the transform (og.shared.shape).

A desc: every field may be omitted and takes its default; `{}` is valid.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `avatar` | `AnyComponent \| null` | `null` | — | — | — | The game's component whose fields every state carries (a locomotion mode, an appearance id): on the og.SharedAvatar entity, and written on each og.RemoteAvatar. Its packed bytes are at most 32. Null: none. |
| `object` | `AnyComponent \| null` | `null` | — | — | — | The game's component every shared object carries (a door's open state, a placed block's material): written on each og.SharedObject entity. Its packed bytes are at most 256. Null: no objects. |
| `event` | `AnyComponent \| null` | `null` | — | — | — | The game's component used as an event record (og.shared.send, og.shared.events): its packed bytes are at most 1024, and an Entity field named `from` is set to the sender's og.RemoteAvatar. Used as a shape only. Null: no events. |

```rust
/// What the game shares besides the transform (og.shared.shape).
#[og::desc]
pub struct SharedShapeDesc {
    /// The game's component whose fields every state carries (a locomotion mode, an appearance id): on the og.SharedAvatar entity, and written on each og.RemoteAvatar. Its packed bytes are at most 32. Null: none.
    pub avatar: Option<AnyComponent>,
    /// The game's component every shared object carries (a door's open state, a placed block's material): written on each og.SharedObject entity. Its packed bytes are at most 256. Null: no objects.
    pub object: Option<AnyComponent>,
    /// The game's component used as an event record (og.shared.send, og.shared.events): its packed bytes are at most 1024, and an Entity field named `from` is set to the sender's og.RemoteAvatar. Used as a shape only. Null: no events.
    pub event: Option<AnyComponent>,
}
```

<sub>Module `shared` line 193</sub>
