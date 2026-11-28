<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`ui`](../ui.md) · [index](../index.md)

<a id="type-Notation"></a>

### `Notation` (enum)

How a number is written.

A string: one of the variants below. The zero value is `"grouped"`.

| Variant | Doc |
|---|---|
| `"grouped"` | Every digit, grouped by thousands (12,840,000). |
| `"compact"` | CLDR compact notation in the active locale (12K, 1.2万), then scientific beyond 10^15. Explicit separators retain custom K/M/B/T notation. |
| `"letters"` | Shortened as idle games do: K, M, B, T, then aa, ab, … az, ba … (1.25ab), never running out. |
| `"scientific"` | Mantissa and exponent past 9,999 (1.28e7). |
| `"engineering"` | As scientific with the exponent a multiple of three (12.8e6). |

```rust
/// How a number is written.
pub enum Notation {
    /// Every digit, grouped by thousands (12,840,000).
    grouped,
    /// CLDR compact notation in the active locale (12K, 1.2万), then scientific beyond 10^15. Explicit separators retain custom K/M/B/T notation.
    compact,
    /// Shortened as idle games do: K, M, B, T, then aa, ab, … az, ba … (1.25ab), never running out.
    letters,
    /// Mantissa and exponent past 9,999 (1.28e7).
    scientific,
    /// As scientific with the exponent a multiple of three (12.8e6).
    engineering,
}
```

<sub>Module `ui` line 545</sub>
