<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`i18n`](../i18n.md) · [index](../index.md)

<a id="fn-formatNumber"></a>

### `og.i18n.formatNumber`

A decimal number using the active locale's grouping, separators, native digits and sign. pseudo/en-XA expands and brackets output; ar-XB also isolates it right-to-left. Pseudo requests remain active for formatting even when translations fall back to a real table.

```ts
og.i18n.formatNumber(world: World, value: number, format?: DecimalFormat): string
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world (its active locale). |
| `value` | `number` | no | The number. |
| `format` | `DecimalFormat` | yes | Precision and grouping. |

**Returns** `string`.

Binding symbol `og_i18n_format_number` · publish builds: kept

```rust
/// A decimal number using the active locale's grouping, separators, native digits and sign. pseudo/en-XA expands and brackets output; ar-XB also isolates it right-to-left. Pseudo requests remain active for formatting even when translations fall back to a real table.
pub fn formatNumber(
    /// The world (its active locale).
    world: World,
    /// The number.
    value: f64,
    /// Precision and grouping.
    #[og::optional]
    format: DecimalFormat,
) -> String {
}
```

<sub>Module `i18n` line 129</sub>
