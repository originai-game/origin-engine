<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`platform`](../platform.md) · [index](../index.md)

<a id="record-PlatformAnswered"></a>

### `og.PlatformAnswered` (event)

An answer arrived: sent by og.platform at the start of the tick it was applied, read by systems the tick after (og.platform.result has it at once).

Token `og.PlatformAnswered`, registered under the schema name `og.PlatformAnswered`; its value type is `PlatformAnswered`.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `request` | `number` | `0` | — | — | — | The call's request number. |
| `ok` | `boolean` | `false` | — | — | — | Whether it succeeded; og.platform.result has the data or the error. |

```rust
/// An answer arrived: sent by og.platform at the start of the tick it was applied, read by systems the tick after (og.platform.result has it at once).
#[og::event]
pub struct PlatformAnswered {
    /// The call's request number.
    pub request: u32,
    /// Whether it succeeded; og.platform.result has the data or the error.
    pub ok: bool,
}
```

<sub>Module `platform` line 30</sub>
