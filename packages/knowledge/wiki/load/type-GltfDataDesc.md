<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`load`](../load.md) · [index](../index.md)

<a id="type-GltfDataDesc"></a>

### `GltfDataDesc` (desc struct)

How og.load.gltfData reads a model.

A desc: every field may be omitted and takes its default; `{}` is valid.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `budget` | `LoadBudget` | `{}` | — | — | — | The limits it is held to. |

```rust
/// How og.load.gltfData reads a model.
#[og::desc]
pub struct GltfDataDesc {
    /// The limits it is held to.
    pub budget: LoadBudget,
}
```

<sub>Module `load` line 805</sub>
