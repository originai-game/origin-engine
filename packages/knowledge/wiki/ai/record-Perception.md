<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`ai`](../ai.md) · [index](../index.md)

<a id="record-Perception"></a>

### `og.Perception` (component)

What an agent sees and hears. It sees the nearest og.Perceivable of another team within `sight`, inside the `fov` cone around `forward` (or the way it last moved), unless a collider is in the way; it hears a spatial sound that starts (og.SoundStarted) or a game noise (og.ai.noise) within `hearing` times its loudness, except its own: a sound of its entity or of an entity under it (og.Parent), or a noise whose NoiseDesc.source is one of them.

Also known as: line of sight, vision cone, sight, hearing, detection, Unreal AIPerception, stealth awareness

Token `og.Perception`, registered under the schema name `og.Perception`; its value type is `Perception`.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `sight` | `number` | `8` | 0 … 500 | `m` | tunable | How far it sees. |
| `fov` | `number` | `120` | 0 … 360 | `deg` | tunable | The width of its view cone (360: all round). |
| `eyeHeight` | `number` | `0` | -10 … 10 | `m` | — | Its eyes are this far above its position (+y). |
| `occlude` | `boolean` | `true` | — | — | — | Colliders hide what is behind them. |
| `occluderMask` | `number` | `0` | — | — | — | Collision layers that block sight (0: every layer). |
| `hearing` | `number` | `6` | 0 … 500 | `m` | tunable | How far it hears a sound of loudness 1 (a source's volume). |
| `memory` | `number` | `3` | 0 … 600 | `s` | tunable | How long a lost target stays its target. |
| `team` | `number` | `0` | — | — | — | Its team: it perceives og.Perceivable entities of other teams. |
| `forward` | `Vector3` | `{ x: 0, y: 0, z: 0 }` | — | — | — | Where it looks; zero: the way it last moved (before it moves, the way its Transform faces: +Z in 3D, +X in 2D). |
| `target` | `Entity` | `0` | — | — | read only | What it sees or remembers seeing (written by og.ai). |
| `sees` | `boolean` | `false` | — | — | read only | It sees the target now (written by og.ai). |
| `lastSeen` | `Vector3` | `{ x: 0, y: 0, z: 0 }` | — | `m` | read only, worldspace `world` | Where it last saw the target (written by og.ai). |
| `sinceSeen` | `number` | `1000000` | — | `s` | read only | Seconds since it last saw a target (written by og.ai; 1e6 before the first time). |
| `heard` | `boolean` | `false` | — | — | read only | It heard something this tick (written by og.ai). |
| `heardAt` | `Vector3` | `{ x: 0, y: 0, z: 0 }` | — | `m` | read only, worldspace `world` | Where it last heard something (written by og.ai). |
| `sinceHeard` | `number` | `1000000` | — | `s` | read only | Seconds since it last heard something (written by og.ai; 1e6 before the first time). |

```rust
/// What an agent sees and hears. It sees the nearest og.Perceivable of another team within `sight`, inside the `fov` cone around `forward` (or the way it last moved), unless a collider is in the way; it hears a spatial sound that starts (og.SoundStarted) or a game noise (og.ai.noise) within `hearing` times its loudness, except its own: a sound of its entity or of an entity under it (og.Parent), or a noise whose NoiseDesc.source is one of them.
#[og::aliases(
    "line of sight, vision cone, sight, hearing, detection, Unreal AIPerception, stealth awareness"
)]
#[og::component]
pub struct Perception {
    /// How far it sees.
    #[og::default(8)]
    #[og::min(0)]
    #[og::max(500)]
    #[og::unit(m)]
    #[og::tunable]
    pub sight: f32,
    /// The width of its view cone (360: all round).
    #[og::default(120)]
    #[og::min(0)]
    #[og::max(360)]
    #[og::unit(deg)]
    #[og::tunable]
    pub fov: f32,
    /// Its eyes are this far above its position (+y).
    #[og::min(-10)]
    #[og::max(10)]
    #[og::unit(m)]
    pub eyeHeight: f32,
    /// Colliders hide what is behind them.
    #[og::default(true)]
    pub occlude: bool,
    /// Collision layers that block sight (0: every layer).
    pub occluderMask: u32,
    /// How far it hears a sound of loudness 1 (a source's volume).
    #[og::default(6)]
    #[og::min(0)]
    #[og::max(500)]
    #[og::unit(m)]
    #[og::tunable]
    pub hearing: f32,
    /// How long a lost target stays its target.
    #[og::default(3)]
    #[og::min(0)]
    #[og::max(600)]
    #[og::unit(s)]
    #[og::tunable]
    pub memory: f32,
    /// Its team: it perceives og.Perceivable entities of other teams.
    pub team: u32,
    /// Where it looks; zero: the way it last moved (before it moves, the way its Transform faces: +Z in 3D, +X in 2D).
    pub forward: Vector3,
    /// What it sees or remembers seeing (written by og.ai).
    #[og::readonly]
    pub target: Entity,
    /// It sees the target now (written by og.ai).
    #[og::readonly]
    pub sees: bool,
    /// Where it last saw the target (written by og.ai).
    #[og::unit(m)]
    #[og::worldspace(world)]
    #[og::readonly]
    pub lastSeen: Vector3,
    /// Seconds since it last saw a target (written by og.ai; 1e6 before the first time).
    #[og::default(1000000)]
    #[og::unit(s)]
    #[og::readonly]
    pub sinceSeen: f32,
    /// It heard something this tick (written by og.ai).
    #[og::readonly]
    pub heard: bool,
    /// Where it last heard something (written by og.ai).
    #[og::unit(m)]
    #[og::worldspace(world)]
    #[og::readonly]
    pub heardAt: Vector3,
    /// Seconds since it last heard something (written by og.ai; 1e6 before the first time).
    #[og::default(1000000)]
    #[og::unit(s)]
    #[og::readonly]
    pub sinceHeard: f32,
}
```

<sub>Module `ai` line 53</sub>
