<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`tilemap`](../tilemap.md) · [index](../index.md)

<a id="type-ResizeDesc"></a>

### `ResizeDesc` (desc struct)

A new size for a map, and where its cells go.

A desc: every field may be omitted and takes its default; `{}` is valid.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `map` | `TilemapAsset` | `0` | — | — | — | The map: og.load.tilemap's or og.tilemap.create's. |
| `width` | `number` | `16` | ≥ 1 | — | — | Cells across. |
| `height` | `number` | `16` | ≥ 1 | — | — | Cells down. |
| `x` | `number` | `0` | — | — | — | Where the old cell 0 0 lands: columns added on the left (negative crops them). |
| `y` | `number` | `0` | — | — | — | Rows added at the top (negative crops them). |

```rust
/// A new size for a map, and where its cells go.
#[og::desc]
pub struct ResizeDesc {
    /// The map: og.load.tilemap's or og.tilemap.create's.
    pub map: TilemapAsset,
    /// Cells across.
    #[og::default(16)]
    #[og::min(1)]
    pub width: u32,
    /// Cells down.
    #[og::default(16)]
    #[og::min(1)]
    pub height: u32,
    /// Where the old cell 0 0 lands: columns added on the left (negative crops them).
    pub x: i32,
    /// Rows added at the top (negative crops them).
    pub y: i32,
}
```

<sub>Module `tilemap` line 188</sub>
