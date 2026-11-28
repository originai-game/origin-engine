<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`anim`](../anim.md) · [index](../index.md)

<a id="type-BlendshapeSource"></a>

### `BlendshapeSource` (enum)

Who decides blendshape weights.

A string: one of the variants below. The zero value is `"component"`.

| Variant | Doc |
|---|---|
| `"component"` | Game code writes w0...w7. |
| `"clips"` | The playing clips' weight channels write them. |

```rust
/// Who decides blendshape weights.
pub enum BlendshapeSource {
    /// Game code writes w0...w7.
    component,
    /// The playing clips' weight channels write them.
    clips,
}
```

<sub>Module `anim` line 71</sub>
