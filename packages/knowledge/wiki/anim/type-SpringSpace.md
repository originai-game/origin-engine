<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`anim`](../anim.md) · [index](../index.md)

<a id="type-SpringSpace"></a>

### `SpringSpace` (enum)

Where a spring bone's tails move.

A string: one of the variants below. The zero value is `"world"`.

| Variant | Doc |
|---|---|
| `"world"` | The frame the skeleton entity's og.Transform is written in: the chain lags behind the entity's motion (walking, root motion, a jump). |
| `"model"` | The skeleton's model space: only the animation moves the chain (a teleport or a vehicle carrying the entity does not). |

```rust
/// Where a spring bone's tails move.
pub enum SpringSpace {
    /// The frame the skeleton entity's og.Transform is written in: the chain lags behind the entity's motion (walking, root motion, a jump).
    world,
    /// The skeleton's model space: only the animation moves the chain (a teleport or a vehicle carrying the entity does not).
    model,
}
```

<sub>Module `anim` line 566</sub>
