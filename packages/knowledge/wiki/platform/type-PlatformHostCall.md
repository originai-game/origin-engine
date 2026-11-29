<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`platform`](../platform.md) · [index](../index.md)

<a id="type-PlatformHostCall"></a>

### `PlatformHostCall` (struct)

One queued host call carried by og_platform_take as OGWire.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `request` | `number` | `0` | — | — | — | Its request number. |
| `method` | `string` | `""` | — | — | — | The provider method. |
| `args` | `WireValue` | `null` | — | — | — | The method's arguments, including provider-defined values. |
| `tick` | `number` | `0` | — | — | — | The tick that made the request. |

```rust
/// One queued host call carried by og_platform_take as OGWire.
pub struct PlatformHostCall {
    /// Its request number.
    pub request: u32,
    /// The provider method.
    pub method: String,
    /// The method's arguments, including provider-defined values.
    pub args: WireValue,
    /// The tick that made the request.
    pub tick: f64,
}
```

<sub>Module `platform` line 148</sub>
