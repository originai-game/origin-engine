<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`i18n`](../i18n.md) · [index](../index.md)

<a id="type-DateStyle"></a>

### `DateStyle` (enum)

How much of a date to write (CLDR's styles; en shown).

A string: one of the variants below. The zero value is `"medium"`.

| Variant | Doc |
|---|---|
| `"medium"` | `Nov 2, 2026`. |
| `"short"` | `11/2/26`. |
| `"long"` | `November 2, 2026`. |
| `"full"` | `Monday, November 2, 2026`. |
| `"monthYear"` | A calendar heading: `November 2026`, `2026年11月`. |
| `"monthName"` | The stand-alone month name: `November`. |
| `"weekday"` | The weekday name: `Monday`. |
| `"weekdayShort"` | The abbreviated weekday: `Mon`. |

```rust
/// How much of a date to write (CLDR's styles; en shown).
pub enum DateStyle {
    /// `Nov 2, 2026`.
    medium,
    /// `11/2/26`.
    short,
    /// `November 2, 2026`.
    long,
    /// `Monday, November 2, 2026`.
    full,
    /// A calendar heading: `November 2026`, `2026年11月`.
    monthYear,
    /// The stand-alone month name: `November`.
    monthName,
    /// The weekday name: `Monday`.
    weekday,
    /// The abbreviated weekday: `Mon`.
    weekdayShort,
}
```

<sub>Module `i18n` line 5</sub>
