<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`anim`](../anim.md) · [index](../index.md)

<a id="type-Rig2DInfo"></a>

### `Rig2DInfo` (struct)

What og.load.rig2d registered, or og.anim.rig2dInfo reads back from a handle.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `rig` | `Rig2D` | `0` | — | — | — | What Skeleton2D.rig takes. |
| `texture` | `Texture` | `0` | — | — | — | The rig's texture (loaded with it). |
| `unit` | `number` | `0` | — | — | — | Pixels of the rig per world unit. |
| `bones` | `readonly string[]` | `[]` | — | — | — | The bones' names, parents first. |
| `slots` | `readonly string[]` | `[]` | — | — | — | The slots' names, in draw order. |
| `constraints` | `readonly string[]` | `[]` | — | — | — | The IK constraints' names: an index here is IkTarget2D.constraint. |
| `skins` | `readonly string[]` | `[]` | — | — | — | Its skins' names, `default` (the rig's own attachments) first: an index here is Skeleton2D.skin. |
| `clips` | `readonly Rig2DClipInfo[]` | `[]` | — | — | — | Its clips, in file order. |

```rust
/// What og.load.rig2d registered, or og.anim.rig2dInfo reads back from a handle.
pub struct Rig2DInfo {
    /// What Skeleton2D.rig takes.
    pub rig: Rig2D,
    /// The rig's texture (loaded with it).
    pub texture: Texture,
    /// Pixels of the rig per world unit.
    pub unit: f32,
    /// The bones' names, parents first.
    pub bones: List<String>,
    /// The slots' names, in draw order.
    pub slots: List<String>,
    /// The IK constraints' names: an index here is IkTarget2D.constraint.
    pub constraints: List<String>,
    /// Its skins' names, `default` (the rig's own attachments) first: an index here is Skeleton2D.skin.
    pub skins: List<String>,
    /// Its clips, in file order.
    pub clips: List<Rig2DClipInfo>,
}
```

<sub>Module `anim` line 1281</sub>
