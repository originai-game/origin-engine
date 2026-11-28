<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`ui`](../ui.md) · [index](../index.md)

<a id="type-TextAlign"></a>

### `TextAlign` (enum)

How the lines of a label align.

A string: one of the variants below. The zero value is `"start"`.

| Variant | Doc |
|---|---|
| `"start"` | To the start (left). |
| `"center"` | Centred. |
| `"end"` | To the end (right). |

```rust
/// How the lines of a label align.
pub enum TextAlign {
    /// To the start (left).
    start,
    /// Centred.
    center,
    /// To the end (right).
    end,
}
```

<sub>Module `ui` line 5</sub>
