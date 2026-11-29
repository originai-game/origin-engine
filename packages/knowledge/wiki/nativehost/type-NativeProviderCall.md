<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`nativehost`](../nativehost.md) · [index](../index.md)

<a id="type-NativeProviderCall"></a>

### `NativeProviderCall` (struct)

A store library's private method and its provider-defined payload. The

library answers Result<WireValue> in OGWire; null is an ordinary payload value.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `method` | `string` | `""` | — | — | — | Provider-defined method name. |
| `args` | `WireValue` | `null` | — | — | — | Provider-defined arguments; null without arguments. |

```rust
/// A store library's private method and its provider-defined payload. The
/// library answers Result<WireValue> in OGWire; null is an ordinary payload value.
pub struct NativeProviderCall {
    /// Provider-defined method name.
    pub method: String,
    /// Provider-defined arguments; null without arguments.
    pub args: WireValue,
}
```

<sub>Module `nativehost` line 285</sub>
