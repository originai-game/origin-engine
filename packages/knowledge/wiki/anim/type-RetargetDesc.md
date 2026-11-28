<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`anim`](../anim.md) · [index](../index.md)

<a id="type-RetargetDesc"></a>

### `RetargetDesc` (desc struct)

A clip made for one skeleton, to play on another (other proportions, rest pose or bone names).

A desc: every field may be omitted and takes its default; `{}` is valid.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `clip` | `ClipAsset` | `0` | — | — | — | The clip, made for `source`. |
| `source` | `SkeletonAsset` | `0` | — | — | — | The skeleton the clip was made for (og.load.animation's `skeleton`: a character's, or an animation library's). |
| `target` | `SkeletonAsset` | `0` | — | — | — | The skeleton that will play it. |
| `sourceRig` | `Rig` | `0` | — | — | — | How the source's bones are named (og.load.rig); 0 detects them. |
| `targetRig` | `Rig` | `0` | — | — | — | How the target's bones are named; 0 detects them. |
| `footIk` | `boolean` | `true` | — | — | — | Solve the legs so a planted foot stays planted on the target's ground (and the hips lower when a leg cannot reach). |

```rust
/// A clip made for one skeleton, to play on another (other proportions, rest pose or bone names).
#[og::desc]
pub struct RetargetDesc {
    /// The clip, made for `source`.
    pub clip: ClipAsset,
    /// The skeleton the clip was made for (og.load.animation's `skeleton`: a character's, or an animation library's).
    pub source: SkeletonAsset,
    /// The skeleton that will play it.
    pub target: SkeletonAsset,
    /// How the source's bones are named (og.load.rig); 0 detects them.
    pub sourceRig: Rig,
    /// How the target's bones are named; 0 detects them.
    pub targetRig: Rig,
    /// Solve the legs so a planted foot stays planted on the target's ground (and the hips lower when a leg cannot reach).
    #[og::default(true)]
    pub footIk: bool,
}
```

<sub>Module `anim` line 984</sub>
