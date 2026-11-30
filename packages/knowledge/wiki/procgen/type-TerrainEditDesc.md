<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`procgen`](../procgen.md) · [index](../index.md)

<a id="type-TerrainEditDesc"></a>

### `TerrainEditDesc` (desc struct)

An edit layer: hand edits laid over the heights, the paint overlay and the holes as the stages before it left them, in metres about the terrain's centre. Positions are metres, never samples, and heights it does not state come from the ground it receives, so the edits hold when the seed, the samples or an earlier stage change; editing one re-runs this stage and the stages after it.

A desc: every field may be omitted and takes its default; `{}` is valid.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `mask` | `EditMaskDesc \| null` | `null` | — | — | — | Where the layer acts; absent, everywhere. |
| `edits` | `readonly TerrainEditOp[]` | `[]` | — | — | — | The edits, in order, each over what the one before it left. |

```rust
/// An edit layer: hand edits laid over the heights, the paint overlay and the holes as the stages before it left them, in metres about the terrain's centre. Positions are metres, never samples, and heights it does not state come from the ground it receives, so the edits hold when the seed, the samples or an earlier stage change; editing one re-runs this stage and the stages after it.
#[og::desc]
pub struct TerrainEditDesc {
    /// Where the layer acts; absent, everywhere.
    pub mask: Option<EditMaskDesc>,
    /// The edits, in order, each over what the one before it left.
    pub edits: List<TerrainEditOp>,
}
```

<sub>Module `procgen` line 1788</sub>
