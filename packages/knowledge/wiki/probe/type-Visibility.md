<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`probe`](../probe.md) · [index](../index.md)

<a id="type-Visibility"></a>

### `Visibility` (struct)

One entity's verdict in the main camera's cull of the last frame drawn, as the culls that drew it decided (the GPU's with occlusion, or the CPU's). Natively the frame drawn last; on the web the newest whose GPU readback has landed, a frame or two before.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `visible` | `boolean \| null` | `null` | — | — | — | Whether the camera draws it: true for drawn and hlod, null for untracked. |
| `reason` | `DrawReason` | `"drawn"` | — | — | — | Why. |
| `detail` | `string` | `""` | — | — | optional | What the reason names: the hiding field, the loading asset, the untracked component; absent for none. |
| `drawn` | `number` | `0` | — | — | — | Its drawables (instances, skinned instances, sprites, terrains) that survived the cull. |
| `culled` | `number` | `0` | — | — | — | Its drawables culled by the layers, the view or the occluders. |

```rust
/// One entity's verdict in the main camera's cull of the last frame drawn, as the culls that drew it decided (the GPU's with occlusion, or the CPU's). Natively the frame drawn last; on the web the newest whose GPU readback has landed, a frame or two before.
pub struct Visibility {
    /// Whether the camera draws it: true for drawn and hlod, null for untracked.
    pub visible: Option<bool>,
    /// Why.
    pub reason: DrawReason,
    /// What the reason names: the hiding field, the loading asset, the untracked component; absent for none.
    #[og::optional]
    pub detail: String,
    /// Its drawables (instances, skinned instances, sprites, terrains) that survived the cull.
    pub drawn: u32,
    /// Its drawables culled by the layers, the view or the occluders.
    pub culled: u32,
}
```

<sub>Module `probe` line 673</sub>
