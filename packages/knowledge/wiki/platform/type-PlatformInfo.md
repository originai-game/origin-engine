<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`platform`](../platform.md) · [index](../index.md)

<a id="type-PlatformInfo"></a>

### `PlatformInfo` (struct)

What answers platform calls here.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `host` | `string` | `""` | — | — | — | `player` (a Player frames the game), `local` (the native host's JSON store or the browser's own storage) or `none`. |
| `capabilities` | `readonly string[]` | `[]` | — | — | — | The methods it answers, by name (`purchase.buy`, `ad.show`): og.platform.supports asks for one. |
| `pending` | `number` | `0` | — | — | — | Calls not answered yet. |
| `clock` | `string` | `""` | — | — | — | Whose clock og.platform.now and the answers' `time` read: `player` (the Player's answers carry its time), `browser` (the web host's own clock), `system` (the native host's), `fixed` (`og run --clock` and playtests: it starts where told and moves with the ticks) or `none`. |

```rust
/// What answers platform calls here.
pub struct PlatformInfo {
    /// `player` (a Player frames the game), `local` (the native host's JSON store or the browser's own storage) or `none`.
    pub host: String,
    /// The methods it answers, by name (`purchase.buy`, `ad.show`): og.platform.supports asks for one.
    pub capabilities: List<String>,
    /// Calls not answered yet.
    pub pending: u32,
    /// Whose clock og.platform.now and the answers' `time` read: `player` (the Player's answers carry its time), `browser` (the web host's own clock), `system` (the native host's), `fixed` (`og run --clock` and playtests: it starts where told and moves with the ticks) or `none`.
    pub clock: String,
}
```

<sub>Module `platform` line 228</sub>
