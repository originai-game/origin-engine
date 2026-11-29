<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`procgen`](../procgen.md) · [index](../index.md)

<a id="type-ChannelsDesc"></a>

### `ChannelsDesc` (desc struct)

Authored valley and river centre lines, carved after the steps before them.

A desc: every field may be omitted and takes its default; `{}` is valid.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `lines` | `readonly TerrainChannelDesc[]` | `[]` | — | — | — | The lines; their river segments' lengths add to riverLength. |

```rust
/// Authored valley and river centre lines, carved after the steps before them.
#[og::desc]
pub struct ChannelsDesc {
    /// The lines; their river segments' lengths add to riverLength.
    pub lines: List<TerrainChannelDesc>,
}
```

<sub>Module `procgen` line 1247</sub>
