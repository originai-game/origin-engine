<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`procgen`](../procgen.md) · [index](../index.md)

<a id="type-EditStampBlend"></a>

### `EditStampBlend` (enum)

How a stamp's heights meet the ground.

A string: one of the variants below. The zero value is `"add"`.

| Variant | Doc |
|---|---|
| `"add"` | The ground plus the stamp's heights (a mound, a crater). |
| `"raise"` | The higher of the ground and the stamp's surface. |
| `"lower"` | The lower of the two. |
| `"replace"` | The stamp's surface. |

```rust
/// How a stamp's heights meet the ground.
pub enum EditStampBlend {
    /// The ground plus the stamp's heights (a mound, a crater).
    add,
    /// The higher of the ground and the stamp's surface.
    raise,
    /// The lower of the two.
    lower,
    /// The stamp's surface.
    replace,
}
```

<sub>Module `procgen` line 1609</sub>
