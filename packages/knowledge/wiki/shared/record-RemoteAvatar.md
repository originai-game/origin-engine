<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`shared`](../shared.md) · [index](../index.md)

<a id="record-RemoteAvatar"></a>

### `og.RemoteAvatar` (component)

Another visitor in sight, written by the engine: it spawns the entity with an og.Transform (and the game's avatar component, og.shared.shape) when the visitor comes into sight, moves it every tick, and despawns it when the visitor leaves. The game adds its own visuals to it. Who it is: og.shared.remote.

Also known as: other visitors online, remote avatar, networked avatar, replicated entity, ghost, proxy

Token `og.RemoteAvatar`, registered under the schema name `og.RemoteAvatar`; its value type is `RemoteAvatar`.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `id` | `number` | `0` | — | — | read only | This client's number for it, while it is in sight. |
| `kind` | `number` | `0` | — | — | read only | Its kind (og.SharedAvatar.kind). |
| `sinceTick` | `number` | `0` | — | `ticks` | read only | The tick it came into sight. |
| `jumpedTick` | `number` | `0` | — | `ticks` | read only | The tick it last jumped (a teleport: drawn there at once, not moved across); 0 never. |

```rust
/// Another visitor in sight, written by the engine: it spawns the entity with an og.Transform (and the game's avatar component, og.shared.shape) when the visitor comes into sight, moves it every tick, and despawns it when the visitor leaves. The game adds its own visuals to it. Who it is: og.shared.remote.
#[og::aliases(
    "other visitors online, remote avatar, networked avatar, replicated entity, ghost, proxy"
)]
#[og::component]
pub struct RemoteAvatar {
    /// This client's number for it, while it is in sight.
    #[og::readonly]
    pub id: u32,
    /// Its kind (og.SharedAvatar.kind).
    #[og::readonly]
    pub kind: u32,
    /// The tick it came into sight.
    #[og::unit(ticks)]
    #[og::readonly]
    pub sinceTick: f64,
    /// The tick it last jumped (a teleport: drawn there at once, not moved across); 0 never.
    #[og::unit(ticks)]
    #[og::readonly]
    pub jumpedTick: f64,
}
```

<sub>Module `shared` line 62</sub>
