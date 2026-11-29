<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`platform`](../platform.md) · [index](../index.md)

<a id="type-PlatformHostAnswer"></a>

### `PlatformHostAnswer` (struct)

A provider's answer carried by og_platform_answer as OGWire.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `ok` | `boolean` | `false` | — | — | optional | Whether it succeeded; an absent discriminator is refused. |
| `data` | `WireValue` | `null` | — | — | — | The provider-defined answer on success. |
| `error` | `PlatformHostError` | `{ code: "failed", message: "" }` | — | — | optional | The refusal on failure. |
| `time` | `number` | `0` | — | — | optional | The provider's UTC clock in milliseconds, when known. |
| `clock` | `string` | `""` | — | — | optional | Whose clock time reads. |

```rust
/// A provider's answer carried by og_platform_answer as OGWire.
pub struct PlatformHostAnswer {
    /// Whether it succeeded; an absent discriminator is refused.
    #[og::optional]
    pub ok: bool,
    /// The provider-defined answer on success.
    pub data: WireValue,
    /// The refusal on failure.
    #[og::optional]
    pub error: PlatformHostError,
    /// The provider's UTC clock in milliseconds, when known.
    #[og::optional]
    pub time: f64,
    /// Whose clock time reads.
    #[og::optional]
    pub clock: String,
}
```

<sub>Module `platform` line 175</sub>
