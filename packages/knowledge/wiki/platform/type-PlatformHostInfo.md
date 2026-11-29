<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`platform`](../platform.md) · [index](../index.md)

<a id="type-PlatformHostInfo"></a>

### `PlatformHostInfo` (struct)

Host attachment carried by og_platform_set_host as OGWire.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `host` | `string` | `"none"` | — | — | — | The provider's name, or none without a provider. |
| `capabilities` | `readonly string[]` | `[]` | — | — | — | The methods this provider answers. |
| `time` | `number` | `0` | — | — | optional | The provider's UTC clock in milliseconds, when known. |
| `clock` | `string` | `""` | — | — | optional | Whose clock time reads. |

```rust
/// Host attachment carried by og_platform_set_host as OGWire.
pub struct PlatformHostInfo {
    /// The provider's name, or none without a provider.
    #[og::default("none")]
    pub host: String,
    /// The methods this provider answers.
    pub capabilities: List<String>,
    /// The provider's UTC clock in milliseconds, when known.
    #[og::optional]
    pub time: f64,
    /// Whose clock time reads.
    #[og::optional]
    pub clock: String,
}
```

<sub>Module `platform` line 133</sub>
