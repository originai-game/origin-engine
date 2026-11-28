<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`ui`](../ui.md) · [index](../index.md)

<a id="fn-formatNumber"></a>

### `og.ui.formatNumber`

A number written in a notation: grouped, compact, idle letters, scientific or engineering, with a sign, prefix and suffix and the locale's separators, and past 1e308 through its exponent. Deterministic: the same text on every host.

```ts
og.ui.formatNumber(value: number, format?: NumberFormatDesc): string
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `value` | `number` | no | The number (times 10^format.exponent). |
| `format` | `NumberFormatDesc` | yes | How to write it. |

**Returns** `string`.

Implemented by the TypeScript runtime over the members of this module: no binding symbol.

```rust
/// A number written in a notation: grouped, compact, idle letters, scientific or engineering, with a sign, prefix and suffix and the locale's separators, and past 1e308 through its exponent. Deterministic: the same text on every host.
#[og::host(false)]
pub fn formatNumber(
    /// The number (times 10^format.exponent).
    value: f64,
    /// How to write it.
    format: NumberFormatDesc,
) -> String {
}
```

<sub>Module `ui` line 580</sub>
