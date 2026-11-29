<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`input`](../input.md) · [index](../index.md)

<a id="type-KeyAction"></a>

### `KeyAction` (enum)

What an injected key event does.

A string: one of the variants below. The zero value is `"press"`.

| Variant | Doc |
|---|---|
| `"press"` | Down, then up on the next tick. |
| `"down"` | Held down until an up. |
| `"up"` | Let go. |

```rust
/// What an injected key event does.
pub enum KeyAction {
    /// Down, then up on the next tick.
    press,
    /// Held down until an up.
    down,
    /// Let go.
    up,
}
```

<sub>Module `input` line 825</sub>
