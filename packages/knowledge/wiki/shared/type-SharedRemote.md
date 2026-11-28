<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`shared`](../shared.md) · [index](../index.md)

<a id="type-SharedRemote"></a>

### `SharedRemote` (struct)

Who an og.RemoteAvatar is.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `player` | `string` | `""` | — | — | — | Its opaque player id. |
| `name` | `string` | `""` | — | — | — | Its display name. |
| `kind` | `number` | `0` | — | — | — | Its kind. |
| `sinceTick` | `number` | `0` | — | `ticks` | — | The tick it came into sight. |

```rust
/// Who an og.RemoteAvatar is.
pub struct SharedRemote {
    /// Its opaque player id.
    pub player: String,
    /// Its display name.
    pub name: String,
    /// Its kind.
    pub kind: u32,
    /// The tick it came into sight.
    #[og::unit(ticks)]
    pub sinceTick: f64,
}
```

<sub>Module `shared` line 212</sub>
