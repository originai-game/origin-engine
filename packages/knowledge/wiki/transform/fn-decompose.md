<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`transform`](../transform.md) · [index](../index.md)

<a id="fn-decompose"></a>

### `og.transform.decompose`

Position, rotation and scale from a matrix, as three.js Matrix4.decompose.

```ts
og.transform.decompose(matrix: Matrix4): Transform
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `matrix` | `Matrix4` | no | An affine matrix. |

**Returns** `Transform`.

Binding symbol `og_transform_decompose` · publish builds: kept

```rust
/// Position, rotation and scale from a matrix, as three.js Matrix4.decompose.
pub fn decompose(
    /// An affine matrix.
    matrix: Matrix4,
) -> Transform {
}
```

<sub>Module `transform` line 133</sub>
