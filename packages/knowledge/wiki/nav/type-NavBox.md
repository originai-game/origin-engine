<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`nav`](../nav.md) · [index](../index.md)

<a id="type-NavBox"></a>

### `NavBox` (desc struct)

An axis-aligned box.

A desc: every field may be omitted and takes its default; `{}` is valid.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `min` | `Vector3` | `{ x: 0, y: 0, z: 0 }` | — | `m` | — | Its lowest corner. |
| `max` | `Vector3` | `{ x: 0, y: 0, z: 0 }` | — | `m` | — | Its highest corner. |

```rust
/// An axis-aligned box.
#[og::desc]
pub struct NavBox {
    /// Its lowest corner.
    #[og::unit(m)]
    pub min: Vector3,
    /// Its highest corner.
    #[og::unit(m)]
    pub max: Vector3,
}
```

<sub>Module `nav` line 495</sub>
