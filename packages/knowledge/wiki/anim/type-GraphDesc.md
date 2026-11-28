<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`anim`](../anim.md) · [index](../index.md)

<a id="type-GraphDesc"></a>

### `GraphDesc` (desc struct)

A blend-tree graph to register.

A desc: every field may be omitted and takes its default; `{}` is valid.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `params` | `readonly string[]` | `[]` | — | — | — | At most eight unique parameter names, in AnimationGraph p0..p7 order. |
| `motions` | `Readonly<Record<string, GraphMotion>>` | `{}` | — | — | — | Named clip and blend motions; cycles are rejected. |
| `layers` | `readonly GraphLayer[]` | `[]` | — | — | — | At least one layer, in playback order. |
| `clips` | `readonly ClipInfo[]` | `[]` | — | — | — | Clip leaves resolve by ClipInfo.name, usually og.load.animation's clips. |
| `sprite` | `boolean` | `false` | — | — | — | Resolve clip names on an entity's flipbook or 2D rig at playback instead; clips is not read. |

```rust
/// A blend-tree graph to register.
#[og::desc]
pub struct GraphDesc {
    /// At most eight unique parameter names, in AnimationGraph p0..p7 order.
    pub params: List<String>,
    /// Named clip and blend motions; cycles are rejected.
    pub motions: Map<GraphMotion>,
    /// At least one layer, in playback order.
    pub layers: List<GraphLayer>,
    /// Clip leaves resolve by ClipInfo.name, usually og.load.animation's clips.
    pub clips: List<ClipInfo>,
    /// Resolve clip names on an entity's flipbook or 2D rig at playback instead; clips is not read.
    pub sprite: bool,
}
```

<sub>Module `anim` line 914</sub>
