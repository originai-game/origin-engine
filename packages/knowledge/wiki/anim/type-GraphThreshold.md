<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`anim`](../anim.md) · [index](../index.md)

<a id="type-GraphThreshold"></a>

### `GraphThreshold` (struct)

One child of a threshold blend.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `motion` | `string` | `""` | — | — | — | A key in GraphDesc.motions. |
| `threshold` | `number` | `0` | — | — | — | Parameter value at this child. Children sort by threshold. |

```rust
/// One child of a threshold blend.
pub struct GraphThreshold {
    /// A key in GraphDesc.motions.
    pub motion: String,
    /// Parameter value at this child. Children sort by threshold.
    pub threshold: f32,
}
```

<sub>Module `anim` line 810</sub>
