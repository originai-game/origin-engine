<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`i18n`](../i18n.md) · [index](../index.md)

<a id="type-DecimalFormat"></a>

### `DecimalFormat` (desc struct)

Decimal formatting from the engine's shared CLDR data; no host Intl dependency.

A desc: every field may be omitted and takes its default; `{}` is valid.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `decimals` | `number \| null` | `null` | — | — | — | Exactly this many fractional digits (clamped to 20); null keeps up to three without trailing zeros. |
| `grouping` | `boolean \| null` | `null` | — | — | — | Use the locale's digit grouping; null defaults to true. |

```rust
/// Decimal formatting from the engine's shared CLDR data; no host Intl dependency.
#[og::desc]
pub struct DecimalFormat {
    /// Exactly this many fractional digits (clamped to 20); null keeps up to three without trailing zeros.
    pub decimals: Option<u32>,
    /// Use the locale's digit grouping; null defaults to true.
    pub grouping: Option<bool>,
}
```

<sub>Module `i18n` line 120</sub>
