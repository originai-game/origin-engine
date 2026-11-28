<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`anim`](../anim.md) · [index](../index.md)

<a id="type-IkSolver"></a>

### `IkSolver` (enum)

How an IK chain is solved.

A string: one of the variants below. The zero value is `"twoBone"`.

| Variant | Doc |
|---|---|
| `"twoBone"` | Analytic two-bone (thigh, shin, foot), bending towards the pole. |
| `"fabrik"` | FABRIK over `bones` bones, iteratively. |

```rust
/// How an IK chain is solved.
pub enum IkSolver {
    /// Analytic two-bone (thigh, shin, foot), bending towards the pole.
    twoBone,
    /// FABRIK over `bones` bones, iteratively.
    fabrik,
}
```

<sub>Module `anim` line 83</sub>
