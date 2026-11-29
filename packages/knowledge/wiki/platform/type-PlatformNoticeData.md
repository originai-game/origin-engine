<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`platform`](../platform.md) · [index](../index.md)

<a id="type-PlatformNoticeData"></a>

### `PlatformNoticeData` (struct)

A notice og.PlatformNotice announced.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `notice` | `number` | `0` | — | — | — | Its number. |
| `kind` | `string` | `""` | — | — | — | `purchase`, `entitlements`, `invite`, `catalog` or `host`. |
| `data` | `WireValue` | `null` | — | — | — | What it carries (see og.PlatformNoticeKind). |
| `tick` | `number` | `0` | — | — | — | The tick it was applied at. |
| `time` | `number` | `0` | — | `ms` | — | The host's clock when it sent it, UTC milliseconds; 0 when it gave none. |

```rust
/// A notice og.PlatformNotice announced.
pub struct PlatformNoticeData {
    /// Its number.
    pub notice: u32,
    /// `purchase`, `entitlements`, `invite`, `catalog` or `host`.
    pub kind: String,
    /// What it carries (see og.PlatformNoticeKind).
    pub data: WireValue,
    /// The tick it was applied at.
    pub tick: u32,
    /// The host's clock when it sent it, UTC milliseconds; 0 when it gave none.
    #[og::unit(ms)]
    pub time: f64,
}
```

<sub>Module `platform` line 440</sub>
