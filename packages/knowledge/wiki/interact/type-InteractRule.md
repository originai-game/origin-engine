<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`interact`](../interact.md) · [index](../index.md)

<a id="type-InteractRule"></a>

### `InteractRule` (enum)

How an og.Interactor picks its focus among the candidates in range, in its cone and in sight.

A string: one of the variants below. The zero value is `"nearest"`.

| Variant | Doc |
|---|---|
| `"nearest"` | The nearest; equal distances in entity order. |
| `"centred"` | The smallest angle off its forward, then the nearest. |
| `"priority"` | The highest og.Interactable.priority, then the nearest. |

```rust
/// How an og.Interactor picks its focus among the candidates in range, in its cone and in sight.
pub enum InteractRule {
    /// The nearest; equal distances in entity order.
    nearest,
    /// The smallest angle off its forward, then the nearest.
    centred,
    /// The highest og.Interactable.priority, then the nearest.
    priority,
}
```

<sub>Module `interact` line 4</sub>
