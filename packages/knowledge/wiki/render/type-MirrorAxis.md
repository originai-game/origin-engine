<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`render`](../render.md) · [index](../index.md)

<a id="type-MirrorAxis"></a>

### `MirrorAxis` (enum)

The world axis a part is mirrored along, after its placement.

A string: one of the variants below. The zero value is `"none"`.

| Variant | Doc |
|---|---|
| `"none"` | Not mirrored. |
| `"x"` | x negated: the mirror image across the yz plane. |
| `"y"` | y negated: across the xz plane. |
| `"z"` | z negated: across the xy plane. |

```rust
/// The world axis a part is mirrored along, after its placement.
pub enum MirrorAxis {
    /// Not mirrored.
    none,
    /// x negated: the mirror image across the yz plane.
    x,
    /// y negated: across the xz plane.
    y,
    /// z negated: across the xy plane.
    z,
}
```

<sub>Module `render` line 4260</sub>
