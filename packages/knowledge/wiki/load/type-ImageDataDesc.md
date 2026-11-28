<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`load`](../load.md) · [index](../index.md)

<a id="type-ImageDataDesc"></a>

### `ImageDataDesc` (desc struct)

How og.load.imageData reads an image.

A desc: every field may be omitted and takes its default; `{}` is valid.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `kind` | `ImageKind` | `"color"` | — | — | — | How its texels are read. |
| `budget` | `LoadBudget` | `{}` | — | — | — | The limits it is held to. |

```rust
/// How og.load.imageData reads an image.
#[og::desc]
pub struct ImageDataDesc {
    /// How its texels are read.
    pub kind: ImageKind,
    /// The limits it is held to.
    pub budget: LoadBudget,
}
```

<sub>Module `load` line 792</sub>
