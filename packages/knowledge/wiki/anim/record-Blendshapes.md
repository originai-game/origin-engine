<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`anim`](../anim.md) · [index](../index.md)

<a id="record-Blendshapes"></a>

### `og.Blendshapes` (component)

Morph-target weights of the skeleton entity's mesh, in the order of the glTF mesh's targets, up to 64 targets (w0...w7, then `influences`). With `source` clips the playing clips' weight channels write them; with `component` game code does. Under TAA a morphing mesh has motion vectors from its previous weights, so a talking face does not ghost.

Also known as: morph targets, shape keys, facial expression, face expression, smile, blend shapes, three.js morphTargetInfluences

Token `og.Blendshapes`, registered under the schema name `og.Blendshapes`; its value type is `Blendshapes`.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `source` | `BlendshapeSource` | `"component"` | — | — | — | Who decides the weights: component (game code writes w0...w7) or clips (the animation writes them). |
| `mesh` | `number` | `0` | ≥ 0 | — | — | The glTF mesh index whose targets the weights drive (0 is the first mesh). |
| `w0` | `number` | `0` | -1 … 2 | — | tunable | Weight of target 0. |
| `w1` | `number` | `0` | -1 … 2 | — | tunable | Weight of target 1. |
| `w2` | `number` | `0` | -1 … 2 | — | tunable | Weight of target 2. |
| `w3` | `number` | `0` | -1 … 2 | — | tunable | Weight of target 3. |
| `w4` | `number` | `0` | -1 … 2 | — | tunable | Weight of target 4. |
| `w5` | `number` | `0` | -1 … 2 | — | tunable | Weight of target 5. |
| `w6` | `number` | `0` | -1 … 2 | — | tunable | Weight of target 6. |
| `w7` | `number` | `0` | -1 … 2 | — | tunable | Weight of target 7. |
| `influences` | `readonly number[]` | `[]` | — | — | a list of at most 56 `f32` (`List.f32.56`): reads a frozen copy, writes a whole array | Weights of targets 8 to 63, as three.js morphTargetInfluences past the first eight (w0...w7): influences[k] drives target 8 + k; past the list's length 0. A face rig's 52 ARKit shapes fit. Clips write it with `source` clips, as they write w0...w7. |

```rust
/// Morph-target weights of the skeleton entity's mesh, in the order of the glTF mesh's targets, up to 64 targets (w0...w7, then `influences`). With `source` clips the playing clips' weight channels write them; with `component` game code does. Under TAA a morphing mesh has motion vectors from its previous weights, so a talking face does not ghost.
#[og::aliases(
    "morph targets, shape keys, facial expression, face expression, smile, blend shapes, three.js morphTargetInfluences"
)]
#[og::component]
pub struct Blendshapes {
    /// Who decides the weights: component (game code writes w0...w7) or clips (the animation writes them).
    pub source: BlendshapeSource,
    /// The glTF mesh index whose targets the weights drive (0 is the first mesh).
    #[og::min(0)]
    pub mesh: u32,
    /// Weight of target 0.
    #[og::min(-1)]
    #[og::max(2)]
    #[og::tunable]
    pub w0: f32,
    /// Weight of target 1.
    #[og::min(-1)]
    #[og::max(2)]
    #[og::tunable]
    pub w1: f32,
    /// Weight of target 2.
    #[og::min(-1)]
    #[og::max(2)]
    #[og::tunable]
    pub w2: f32,
    /// Weight of target 3.
    #[og::min(-1)]
    #[og::max(2)]
    #[og::tunable]
    pub w3: f32,
    /// Weight of target 4.
    #[og::min(-1)]
    #[og::max(2)]
    #[og::tunable]
    pub w4: f32,
    /// Weight of target 5.
    #[og::min(-1)]
    #[og::max(2)]
    #[og::tunable]
    pub w5: f32,
    /// Weight of target 6.
    #[og::min(-1)]
    #[og::max(2)]
    #[og::tunable]
    pub w6: f32,
    /// Weight of target 7.
    #[og::min(-1)]
    #[og::max(2)]
    #[og::tunable]
    pub w7: f32,
    /// Weights of targets 8 to 63, as three.js morphTargetInfluences past the first eight (w0...w7): influences[k] drives target 8 + k; past the list's length 0. A face rig's 52 ARKit shapes fit. Clips write it with `source` clips, as they write w0...w7.
    pub influences: List<f32, 56>,
}
```

<sub>Module `anim` line 272</sub>
