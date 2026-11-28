<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`i18n`](../i18n.md) · [index](../index.md)

<a id="type-TimeStyle"></a>

### `TimeStyle` (enum)

How much of a time of day to write (en shown).

A string: one of the variants below. The zero value is `"short"`.

| Variant | Doc |
|---|---|
| `"short"` | `3:05 PM`. |
| `"medium"` | `3:05:09 PM`, with seconds. |

```rust
/// How much of a time of day to write (en shown).
pub enum TimeStyle {
    /// `3:05 PM`.
    short,
    /// `3:05:09 PM`, with seconds.
    medium,
}
```

<sub>Module `i18n` line 25</sub>
