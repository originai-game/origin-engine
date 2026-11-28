<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`anim`](../anim.md) · [index](../index.md)

<a id="type-GraphInterrupt"></a>

### `GraphInterrupt` (enum)

Which transitions may interrupt a cross-fade.

A string: one of the variants below. The zero value is `"any"`.

| Variant | Doc |
|---|---|
| `"any"` | Any eligible transition from the new state, including any-state transitions. |
| `"none"` | Complete this fade first. |
| `"source"` | Only transitions from the state being left. |
| `"next"` | Only transitions from the new state itself. |

```rust
/// Which transitions may interrupt a cross-fade.
pub enum GraphInterrupt {
    /// Any eligible transition from the new state, including any-state transitions.
    any,
    /// Complete this fade first.
    none,
    /// Only transitions from the state being left.
    source,
    /// Only transitions from the new state itself.
    next,
}
```

<sub>Module `anim` line 783</sub>
