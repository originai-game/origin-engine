<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`anim`](../anim.md) · [index](../index.md)

<a id="record-FootLock"></a>

### `og.FootLock` (component)

Foot locking: while the playing clips plant `foot`, it stays where it touched the ground through blends and root motion, its leg bent by two-bone IK, keeping its animated orientation; when the clips lift it, it rejoins its animation over `release`. One entity per foot. World state (the `og.anim` state block).

Token `og.FootLock`, registered under the schema name `og.FootLock`; its value type is `FootLock`.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `skeleton` | `Entity` | `0` | — | — | — | The entity with the og.Skeleton whose foot this holds. |
| `foot` | `number` | `0` | ≥ 0 | — | — | The foot joint (an index into the skin's joints); the two bones above it are the leg that bends. |
| `weight` | `number` | `1` | 0 … 1 | — | tunable | How much of the lock is applied (0 = the animated foot, 1 = held). |
| `release` | `number` | `0.15` | 0 … 2 | `s` | tunable | Seconds the foot takes to rejoin its animation once lifted (0: at once). |
| `maxDistance` | `number` | `0.5` | ≥ 0 | `m` | tunable | Farther than this from where the animation puts the foot, the lock lets go (a leg cannot stretch). |
| `groundReach` | `number` | `0` | ≥ 0 | `m` | tunable | Ground ray reach above and below the foot; zero disables grounding. Uses physics colliders, excluding the skeleton owner. |
| `pelvisDrop` | `number` | `0` | ≥ 0 | `m` | tunable | Maximum pelvis lowering towards the ground; zero disables it. |
| `planted` | `boolean` | `false` | — | — | read only | Written: the playing clips plant the foot this tick. |
| `locked` | `boolean` | `false` | — | — | read only | Written: the foot is held at its lock this tick. |

```rust
/// Foot locking: while the playing clips plant `foot`, it stays where it touched the ground through blends and root motion, its leg bent by two-bone IK, keeping its animated orientation; when the clips lift it, it rejoins its animation over `release`. One entity per foot. World state (the `og.anim` state block).
#[og::component]
pub struct FootLock {
    /// The entity with the og.Skeleton whose foot this holds.
    pub skeleton: Entity,
    /// The foot joint (an index into the skin's joints); the two bones above it are the leg that bends.
    #[og::min(0)]
    pub foot: u32,
    /// How much of the lock is applied (0 = the animated foot, 1 = held).
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::tunable]
    pub weight: f32,
    /// Seconds the foot takes to rejoin its animation once lifted (0: at once).
    #[og::default(0.15)]
    #[og::min(0)]
    #[og::max(2)]
    #[og::unit(s)]
    #[og::tunable]
    pub release: f32,
    /// Farther than this from where the animation puts the foot, the lock lets go (a leg cannot stretch).
    #[og::default(0.5)]
    #[og::min(0)]
    #[og::unit(m)]
    #[og::tunable]
    pub maxDistance: f32,
    /// Ground ray reach above and below the foot; zero disables grounding. Uses physics colliders, excluding the skeleton owner.
    #[og::min(0)]
    #[og::unit(m)]
    #[og::tunable]
    pub groundReach: f32,
    /// Maximum pelvis lowering towards the ground; zero disables it.
    #[og::min(0)]
    #[og::unit(m)]
    #[og::tunable]
    pub pelvisDrop: f32,
    /// Written: the playing clips plant the foot this tick.
    #[og::readonly]
    pub planted: bool,
    /// Written: the foot is held at its lock this tick.
    #[og::readonly]
    pub locked: bool,
}
```

<sub>Module `anim` line 478</sub>
