<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`nav`](../nav.md) · [index](../index.md)

<a id="type-FlowDesc"></a>

### `FlowDesc` (desc struct)

A flow field over a grid.

A desc: every field may be omitted and takes its default; `{}` is valid.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `grid` | `Navigation` | `0` | — | — | — | The grid. |
| `targets` | `readonly Vector3[]` | `[]` | — | — | — | Where agents go: each point's cell is a target. |

```rust
/// A flow field over a grid.
#[og::desc]
pub struct FlowDesc {
    /// The grid.
    pub grid: Navigation,
    /// Where agents go: each point's cell is a target.
    pub targets: List<Vector3>,
}
```

<sub>Module `nav` line 486</sub>
