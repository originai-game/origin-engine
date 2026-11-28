<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`shared`](../shared.md) · [index](../index.md)

<a id="record-PresenceEntered"></a>

### `og.PresenceEntered` (event)

A visitor came into sight: its og.RemoteAvatar entity exists from this tick.

Token `og.PresenceEntered`, registered under the schema name `og.PresenceEntered`; its value type is `PresenceEntered`.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `entity` | `Entity` | `0` | — | — | — | Its og.RemoteAvatar entity. |
| `player` | `string` | `""` | — | — | — | Its opaque player id (at most 63 bytes). |
| `name` | `string` | `""` | — | — | — | Its display name (at most 63 bytes). |
| `kind` | `number` | `0` | — | — | — | Its kind. |

```rust
/// A visitor came into sight: its og.RemoteAvatar entity exists from this tick.
#[og::event]
pub struct PresenceEntered {
    /// Its og.RemoteAvatar entity.
    pub entity: Entity,
    /// Its opaque player id (at most 63 bytes).
    pub player: String,
    /// Its display name (at most 63 bytes).
    pub name: String,
    /// Its kind.
    pub kind: u32,
}
```

<sub>Module `shared` line 113</sub>
