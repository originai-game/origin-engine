<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`shared`](../shared.md) · [index](../index.md)

<a id="record-SharedAvatar"></a>

### `og.SharedAvatar` (component)

Marks the one entity whose state this client shares: its og.Transform's position and its yaw (the rotation about y), the velocity its moves imply, and the fields of the game's avatar component (og.shared.shape) on the same entity. The first in entity order is the one shared.

Also known as: local avatar, my character online, networked avatar, replicated avatar

Token `og.SharedAvatar`, registered under the schema name `og.SharedAvatar`; its value type is `SharedAvatar`.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `kind` | `number` | `0` | — | — | — | The avatar's kind: which of the server's movement rules it moves by (its top speed). A token that names a kind wins. |

```rust
/// Marks the one entity whose state this client shares: its og.Transform's position and its yaw (the rotation about y), the velocity its moves imply, and the fields of the game's avatar component (og.shared.shape) on the same entity. The first in entity order is the one shared.
#[og::aliases("local avatar, my character online, networked avatar, replicated avatar")]
#[og::component]
pub struct SharedAvatar {
    /// The avatar's kind: which of the server's movement rules it moves by (its top speed). A token that names a kind wins.
    pub kind: u32,
}
```

<sub>Module `shared` line 54</sub>
