<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`camera`](../camera.md) · [index](../index.md)

<a id="type-CameraLensMode"></a>

### `CameraLensMode` (enum)

The source of a perspective camera's projection and optical effects.

A string: one of the variants below. The zero value is `"artistic"`.

| Variant | Doc |
|---|---|
| `"artistic"` | Use the existing independent artistic parameters. |
| `"physical"` | Use the authored physical lens; incomplete channels keep their artistic projection or disable that physical effect. |

```rust
/// The source of a perspective camera's projection and optical effects.
pub enum CameraLensMode {
    /// Use the existing independent artistic parameters.
    artistic,
    /// Use the authored physical lens; incomplete channels keep their artistic projection or disable that physical effect.
    physical,
}
```

<sub>Module `camera` line 233</sub>
