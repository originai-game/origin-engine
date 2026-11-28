<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`anim`](../anim.md) · [index](../index.md)

<a id="type-GraphComparison"></a>

### `GraphComparison` (enum)

Compare a graph parameter to a number.

A string: one of the variants below. The zero value is `"gt"`.

| Variant | Doc |
|---|---|
| `"gt"` | Greater than. |
| `"ge"` | Greater than or equal. |
| `"lt"` | Less than. |
| `"le"` | Less than or equal. |
| `"eq"` | Equal. |
| `"ne"` | Not equal. |

```rust
/// Compare a graph parameter to a number.
pub enum GraphComparison {
    /// Greater than.
    gt,
    /// Greater than or equal.
    ge,
    /// Less than.
    lt,
    /// Less than or equal.
    le,
    /// Equal.
    eq,
    /// Not equal.
    ne,
}
```

<sub>Module `anim` line 767</sub>
