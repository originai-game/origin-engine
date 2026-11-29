<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`procgen`](../procgen.md) · [index](../index.md)

<a id="type-PlantBranchDesc"></a>

### `PlantBranchDesc` (desc struct)

One limb of an explicit parent-first plant skeleton. No procedural branches are added.

A desc: every field may be omitted and takes its default; `{}` is valid.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `parent` | `number` | `-1` | — | — | — | Earlier branch index; -1 only for the first, sole root. |
| `path` | `readonly Vector3[]` | `[]` | — | — | — | 2..1025 ring centres in metres. The first child centre lies on its parent's centreline within 0.000001 m. Consecutive centres differ. |
| `radii` | `Float32Array` | — | — | — | — | Radius per ring, in metres, each finite and at least 0.0001. Exact authored radii replace taper. |
| `segments` | `number` | `6` | — | — | — | Sides per ring, 3..32. |

```rust
/// One limb of an explicit parent-first plant skeleton. No procedural branches are added.
#[og::desc]
pub struct PlantBranchDesc {
    /// Earlier branch index; -1 only for the first, sole root.
    #[og::default(-1)]
    pub parent: i32,
    /// 2..1025 ring centres in metres. The first child centre lies on its parent's centreline within 0.000001 m. Consecutive centres differ.
    pub path: List<Vector3>,
    /// Radius per ring, in metres, each finite and at least 0.0001. Exact authored radii replace taper.
    pub radii: Float32Array,
    /// Sides per ring, 3..32.
    #[og::default(6)]
    pub segments: u32,
}
```

<sub>Module `procgen` line 3402</sub>
