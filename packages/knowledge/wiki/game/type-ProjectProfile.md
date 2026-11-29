<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`game`](../game.md) · [index](../index.md)

<a id="type-ProjectProfile"></a>

### `ProjectProfile` (enum)

The normalized startup profile. A 2.5d creation uses 3d.

A string: one of the variants below. The zero value is `"3d"`.

| Variant | Doc |
|---|---|
| `"3d"` | Three-dimensional simulation and rendering. |
| `"2d"` | Two-dimensional simulation and rendering. |

```rust
/// The normalized startup profile. A 2.5d creation uses 3d.
pub enum ProjectProfile {
    /// Three-dimensional simulation and rendering.
    #[og::name("3d")]
    V3d,
    /// Two-dimensional simulation and rendering.
    #[og::name("2d")]
    V2d,
}
```

<sub>Module `game` line 407</sub>
