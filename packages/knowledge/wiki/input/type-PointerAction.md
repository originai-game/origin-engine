<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`input`](../input.md) · [index](../index.md)

<a id="type-PointerAction"></a>

### `PointerAction` (enum)

What an injected pointer event does.

A string: one of the variants below. The zero value is `"click"`.

| Variant | Doc |
|---|---|
| `"click"` | Down, then up on the next tick, at the point. |
| `"move"` | A move to the point. |
| `"down"` | A press at the point. |
| `"up"` | A release at the point. |

```rust
/// What an injected pointer event does.
pub enum PointerAction {
    /// Down, then up on the next tick, at the point.
    click,
    /// A move to the point.
    r#move,
    /// A press at the point.
    down,
    /// A release at the point.
    up,
}
```

<sub>Module `input` line 810</sub>
