<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`shared`](../shared.md) · [index](../index.md)

<a id="record-SharedWorld"></a>

### `og.SharedWorld` (resource)

This client's shared-world session: its settings, which the game sets, and where it stands, which the engine writes. Remote avatars are drawn `interpDelayMs` behind the newest server time this client has, between the two states around it.

Also known as: MMO, MMORPG, online presence, see other visitors, shared world, persistent world, open world online, visitors, avatars of others, server authoritative, interest management

Token `og.SharedWorld`, registered under the schema name `og.SharedWorld`; its value type is `SharedWorld`.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `sendRateHz` | `number` | `20` | 1 … 60 | — | — | How often this client proposes its avatar's state, per second (at most the tick rate). |
| `interpDelayMs` | `number` | `100` | 0 … 1000 | `ms` | — | How far behind the newest server time remote avatars are drawn: two snapshots at the server's 20 Hz by default, so a lost one is covered. |
| `extrapolateMs` | `number` | `250` | 0 … 2000 | `ms` | — | How long a remote avatar whose updates stopped keeps moving along its last velocity before it holds. |
| `state` | `SharedState` | `"off"` | — | — | read only | Where the session stands. |
| `inSight` | `number` | `0` | — | — | read only | The remote avatars this client holds now (og.RemoteAvatar entities). |

```rust
/// This client's shared-world session: its settings, which the game sets, and where it stands, which the engine writes. Remote avatars are drawn `interpDelayMs` behind the newest server time this client has, between the two states around it.
#[og::aliases(
    "MMO, MMORPG, online presence, see other visitors, shared world, persistent world, open world online, visitors, avatars of others, server authoritative, interest management"
)]
#[og::resource]
pub struct SharedWorld {
    /// How often this client proposes its avatar's state, per second (at most the tick rate).
    #[og::default(20)]
    #[og::min(1)]
    #[og::max(60)]
    pub sendRateHz: u32,
    /// How far behind the newest server time remote avatars are drawn: two snapshots at the server's 20 Hz by default, so a lost one is covered.
    #[og::default(100)]
    #[og::min(0)]
    #[og::max(1000)]
    #[og::unit(ms)]
    pub interpDelayMs: u32,
    /// How long a remote avatar whose updates stopped keeps moving along its last velocity before it holds.
    #[og::default(250)]
    #[og::min(0)]
    #[og::max(2000)]
    #[og::unit(ms)]
    pub extrapolateMs: u32,
    /// Where the session stands.
    #[og::readonly]
    pub state: SharedState,
    /// The remote avatars this client holds now (og.RemoteAvatar entities).
    #[og::readonly]
    pub inSight: u32,
}
```

<sub>Module `shared` line 23</sub>
