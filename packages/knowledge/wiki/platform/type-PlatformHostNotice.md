<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`platform`](../platform.md) · [index](../index.md)

<a id="type-PlatformHostNotice"></a>

### `PlatformHostNotice` (struct)

Unasked provider input carried by og_platform_notify as OGWire.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `kind` | `PlatformNoticeKind` | `"purchase"` | — | — | optional | Its kind; an absent kind is refused. |
| `data` | `WireValue` | `null` | — | — | — | The provider-defined notice data. |
| `time` | `number` | `0` | — | — | optional | The provider's UTC clock in milliseconds, when known. |
| `clock` | `string` | `""` | — | — | optional | Whose clock time reads. |

```rust
/// Unasked provider input carried by og_platform_notify as OGWire.
pub struct PlatformHostNotice {
    /// Its kind; an absent kind is refused.
    #[og::optional]
    pub kind: PlatformNoticeKind,
    /// The provider-defined notice data.
    pub data: WireValue,
    /// The provider's UTC clock in milliseconds, when known.
    #[og::optional]
    pub time: f64,
    /// Whose clock time reads.
    #[og::optional]
    pub clock: String,
}
```

<sub>Module `platform` line 193</sub>
