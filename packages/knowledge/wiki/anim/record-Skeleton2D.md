<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`anim`](../anim.md) · [index](../index.md)

<a id="record-Skeleton2D"></a>

### `og.Skeleton2D` (component)

Plays a clip of a 2D rig at the entity: og.skeleton2d advances it by Time.scaledDt after the game's systems and fires og.Skeleton2DEvent; its slots draw in order as sprite-batch triangles at `layer`, lit as a sprite there is. `unit` rig pixels make a world unit, +y up; the entity's og.Transform places, turns (about z) and scales it.

Changing `clip` restarts at 0 (or at `time` written that tick); another time is a seek, firing no events. The pose follows these fields, the Transform and its og.IkTarget2D; the playback position is world state (the og.skeleton2d state block).

Token `og.Skeleton2D`, registered under the schema name `og.Skeleton2D`; its value type is `Skeleton2D`.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `rig` | `Rig2D` | `0` | — | — | — | The rig (og.load.rig2d's `rig`); 0 is none. |
| `clip` | `number` | `0` | ≥ 0 | — | — | The clip: an index into Rig2DInfo.clips (og.anim.clip finds one by name). |
| `time` | `number` | `0` | ≥ 0 | `s` | — | Seconds into the clip; written every tick, set it to seek. |
| `speed` | `number` | `1` | -10 … 10 | — | tunable | The playback rate: 1 as authored, 2 twice as fast, negative backwards. |
| `loop` | `boolean` | `true` | — | — | — | Wrap at the clip's end; otherwise hold the last pose and set `finished`. Rig2DInfo.clips says what the rig's author meant. |
| `flipX` | `boolean` | `false` | — | — | — | Mirror the rig left to right about the entity's position (a character facing left). |
| `layer` | `number` | `0` | — | — | — | The sprite layer it draws in, sorted with the sprites there (after them when they share the layer). |
| `skin` | `number` | `0` | ≥ 0 | — | — | The skin it wears: an index into Rig2DInfo.skins (0 is the rig's default). A skin shows its own attachment wherever the setup pose or a clip shows the default's; a slot the skin leaves alone shows the default's. Change it any tick: the pose is drawn from it. |
| `finished` | `boolean` | `false` | — | — | read only | Written: a clip that does not loop reached its end (or its start, played backwards). |
| `blendClip` | `number` | `0` | ≥ 0 | — | — | A second clip blended over `clip` by `blend`: an index into Rig2DInfo.clips. Bone offsets from the setup pose (turns the short way), slot colours and mesh deforms mix by `blend`; attachments, draw order and IK bends come from the heavier clip. Only `clip`'s events fire. |
| `blendTime` | `number` | `0` | ≥ 0 | `s` | — | Seconds into blendClip; advanced with `time` (by `speed`, wrapping when `loop`), set it to seek. |
| `blend` | `number` | `0` | 0 … 1 | — | tunable | How much of the pose blendClip decides: 0 none (the default), 1 all of it. An og.AnimationGraph writes clip, blendClip, their times and blend each tick. |

```rust
/// Plays a clip of a 2D rig at the entity: og.skeleton2d advances it by Time.scaledDt after the game's systems and fires og.Skeleton2DEvent; its slots draw in order as sprite-batch triangles at `layer`, lit as a sprite there is. `unit` rig pixels make a world unit, +y up; the entity's og.Transform places, turns (about z) and scales it.
/// Changing `clip` restarts at 0 (or at `time` written that tick); another time is a seek, firing no events. The pose follows these fields, the Transform and its og.IkTarget2D; the playback position is world state (the og.skeleton2d state block).
#[og::component]
pub struct Skeleton2D {
    /// The rig (og.load.rig2d's `rig`); 0 is none.
    pub rig: Rig2D,
    /// The clip: an index into Rig2DInfo.clips (og.anim.clip finds one by name).
    #[og::min(0)]
    pub clip: u32,
    /// Seconds into the clip; written every tick, set it to seek.
    #[og::min(0)]
    #[og::unit(s)]
    pub time: f32,
    /// The playback rate: 1 as authored, 2 twice as fast, negative backwards.
    #[og::default(1)]
    #[og::min(-10)]
    #[og::max(10)]
    #[og::tunable]
    pub speed: f32,
    /// Wrap at the clip's end; otherwise hold the last pose and set `finished`. Rig2DInfo.clips says what the rig's author meant.
    #[og::default(true)]
    pub r#loop: bool,
    /// Mirror the rig left to right about the entity's position (a character facing left).
    pub flipX: bool,
    /// The sprite layer it draws in, sorted with the sprites there (after them when they share the layer).
    pub layer: i32,
    /// The skin it wears: an index into Rig2DInfo.skins (0 is the rig's default). A skin shows its own attachment wherever the setup pose or a clip shows the default's; a slot the skin leaves alone shows the default's. Change it any tick: the pose is drawn from it.
    #[og::min(0)]
    pub skin: u32,
    /// Written: a clip that does not loop reached its end (or its start, played backwards).
    #[og::readonly]
    pub finished: bool,
    /// A second clip blended over `clip` by `blend`: an index into Rig2DInfo.clips. Bone offsets from the setup pose (turns the short way), slot colours and mesh deforms mix by `blend`; attachments, draw order and IK bends come from the heavier clip. Only `clip`'s events fire.
    #[og::min(0)]
    pub blendClip: u32,
    /// Seconds into blendClip; advanced with `time` (by `speed`, wrapping when `loop`), set it to seek.
    #[og::min(0)]
    #[og::unit(s)]
    pub blendTime: f32,
    /// How much of the pose blendClip decides: 0 none (the default), 1 all of it. An og.AnimationGraph writes clip, blendClip, their times and blend each tick.
    #[og::min(0)]
    #[og::max(1)]
    #[og::tunable]
    pub blend: f32,
}
```

<sub>Module `anim` line 1172</sub>
