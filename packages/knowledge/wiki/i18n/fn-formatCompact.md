<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`i18n`](../i18n.md) · [index](../index.md)

<a id="fn-formatCompact"></a>

### `og.i18n.formatCompact`

A number written short in the active locale: `1.2K`, `12K`, `1.2M` (en), `1,2 Mio.` (de), `1.2万` (ja). Below the locale's first compact size (de compacts no thousands) the whole number, grouped.

```ts
og.i18n.formatCompact(world: World, value: number, decimals?: number): string
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world (its active locale). |
| `value` | `number` | no | The number. |
| `decimals` | `number` | yes | Optional fixed fraction digits, clamped to 20; omitted uses compact precision. |

**Returns** `string`.

Binding symbol `og_i18n_format_compact` · publish builds: kept

```rust
/// A number written short in the active locale: `1.2K`, `12K`, `1.2M` (en), `1,2 Mio.` (de), `1.2万` (ja). Below the locale's first compact size (de compacts no thousands) the whole number, grouped.
pub fn formatCompact(
    /// The world (its active locale).
    world: World,
    /// The number.
    value: f64,
    /// Optional fixed fraction digits, clamped to 20; omitted uses compact precision.
    #[og::optional]
    decimals: u32,
) -> String {
}
```

<sub>Module `i18n` line 141</sub>
