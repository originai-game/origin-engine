<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`nav`](../nav.md) · [index](../index.md)

<a id="type-NavAreaDesc"></a>

### `NavAreaDesc` (desc struct)

A run-time area: the spans under `shape` (their floors from the agent's climb below its bottom to its top) take area `area`, over the baked areas and over run-time areas of lower ids.

A desc: every field may be omitted and takes its default; `{}` is valid.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `shape` | `NavShape` | `{}` | — | — | — | Where. |
| `area` | `number` | `0` | ≤ 63 | — | — | The area id, 0 to 63 (0 is ground). |

```rust
/// A run-time area: the spans under `shape` (their floors from the agent's climb below its bottom to its top) take area `area`, over the baked areas and over run-time areas of lower ids.
#[og::desc]
pub struct NavAreaDesc {
    /// Where.
    pub shape: NavShape,
    /// The area id, 0 to 63 (0 is ground).
    #[og::max(63)]
    pub area: u32,
}
```

<sub>Module `nav` line 384</sub>
