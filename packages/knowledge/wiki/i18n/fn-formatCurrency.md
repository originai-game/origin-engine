<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`i18n`](../i18n.md) · [index](../index.md)

<a id="fn-formatCurrency"></a>

### `og.i18n.formatCurrency`

An amount of money in the active locale: `$1,234.50` (en), `1.234,50 €` (de), `￥1,235` (ja), with the currency's own fraction digits (none for JPY and KRW). A code the subset lacks is written as itself.

```ts
og.i18n.formatCurrency(world: World, amount: number, currency: string): string
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world (its active locale). |
| `amount` | `number` | no | The amount, in the currency's whole units (dollars, not cents). |
| `currency` | `string` | no | An ISO 4217 code: `USD`, `EUR`, `JPY`. |

**Returns** `string`.

Binding symbol `og_i18n_format_currency` · publish builds: kept

```rust
/// An amount of money in the active locale: `$1,234.50` (en), `1.234,50 €` (de), `￥1,235` (ja), with the currency's own fraction digits (none for JPY and KRW). A code the subset lacks is written as itself.
pub fn formatCurrency(
    /// The world (its active locale).
    world: World,
    /// The amount, in the currency's whole units (dollars, not cents).
    amount: f64,
    /// An ISO 4217 code: `USD`, `EUR`, `JPY`.
    currency: String,
) -> String {
}
```

<sub>Module `i18n` line 153</sub>
