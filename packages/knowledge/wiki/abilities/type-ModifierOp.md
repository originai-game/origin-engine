<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`abilities`](../abilities.md) · [index](../index.md)

<a id="type-ModifierOp"></a>

### `ModifierOp` (enum)

How an og.Modifier changes its og.Stat: all adds, then the percents summed, then each multiply.

A string: one of the variants below. The zero value is `"add"`.

| Variant | Doc |
|---|---|
| `"add"` | Adds its amount to the base. |
| `"percent"` | Its amount joins one sum: the value is times 1 + the sum (0.1 and 0.2 make 1.3). |
| `"multiply"` | Times 1 + its amount, one by one (0.1 and 0.2 make 1.32). |

```rust
/// How an og.Modifier changes its og.Stat: all adds, then the percents summed, then each multiply.
pub enum ModifierOp {
    /// Adds its amount to the base.
    add,
    /// Its amount joins one sum: the value is times 1 + the sum (0.1 and 0.2 make 1.3).
    percent,
    /// Times 1 + its amount, one by one (0.1 and 0.2 make 1.32).
    multiply,
}
```

<sub>Module `abilities` line 18</sub>
