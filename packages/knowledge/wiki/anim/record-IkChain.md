<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`anim`](../anim.md) · [index](../index.md)

<a id="record-IkChain"></a>

### `og.IkChain` (component)

An inverse-kinematics constraint on a skeleton, applied after its clips and graph: the chain of `bones` bones ending at joint `tip` turns so the tip reaches `target`. Put it on its own entity (a skeleton can have many chains); chains apply in query order.

Also known as: inverse kinematics, IK, reach, two-bone IK, FABRIK, CCD, hand IK, Unity Two Bone IK constraint

Token `og.IkChain`, registered under the schema name `og.IkChain`; its value type is `IkChain`.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `skeleton` | `Entity` | `0` | — | — | — | The entity with the og.Skeleton this chain bends. |
| `tip` | `number` | `0` | ≥ 0 | — | — | The end joint (an index into the skin's joints): the foot or the hand. |
| `bones` | `number` | `2` | 1 … 32 | — | — | How many bones above the tip turn (two-bone always uses 2). |
| `solver` | `IkSolver` | `"twoBone"` | — | — | — | twoBone (analytic, with a pole) or fabrik (iterative, any length). |
| `target` | `Vector3` | `{ x: 0, y: 0, z: 0 }` | — | `m` | worldspace `hook` | Where the tip should be, in `space`. For `world`: the skeleton Transform's frame (true world without a parent, parent-local otherwise). Fixed targets and poles follow the parent's translation, rotation and scale, keeping a child rider's targets on a moving platform. |
| `pole` | `Vector3` | `{ x: 0, y: 0, z: 0 }` | — | `m` | worldspace `hook` | A point the middle joint bends towards (two-bone); the zero vector keeps the animated bend. |
| `space` | `IkSpace` | `"world"` | — | — | — | What `target` and `pole` are relative to: world (the frame the skeleton entity's og.Transform is in, so its parent's frame for a child entity, not true world) or model. |
| `weight` | `number` | `1` | 0 … 1 | — | tunable | How much of the solved rotation is applied (0 = the animated pose, 1 = fully solved). |
| `iterations` | `number` | `10` | 1 … 64 | — | — | FABRIK iterations at most. |
| `tolerance` | `number` | `0.001` | ≥ 0 | `m` | — | The tip distance (model units) at which the target counts as reached. |
| `reached` | `boolean` | `false` | — | — | read only | Written: the tip is within `tolerance` of the target after solving. |
| `error` | `number` | `0` | — | `m` | read only | Written: the tip's distance from the target after solving, in model units. |

```rust
/// An inverse-kinematics constraint on a skeleton, applied after its clips and graph: the chain of `bones` bones ending at joint `tip` turns so the tip reaches `target`. Put it on its own entity (a skeleton can have many chains); chains apply in query order.
#[og::aliases(
    "inverse kinematics, IK, reach, two-bone IK, FABRIK, CCD, hand IK, Unity Two Bone IK constraint"
)]
#[og::component]
pub struct IkChain {
    /// The entity with the og.Skeleton this chain bends.
    pub skeleton: Entity,
    /// The end joint (an index into the skin's joints): the foot or the hand.
    #[og::min(0)]
    pub tip: u32,
    /// How many bones above the tip turn (two-bone always uses 2).
    #[og::default(2)]
    #[og::min(1)]
    #[og::max(32)]
    pub bones: u32,
    /// twoBone (analytic, with a pole) or fabrik (iterative, any length).
    pub solver: IkSolver,
    /// Where the tip should be, in `space`. For `world`: the skeleton Transform's frame (true world without a parent, parent-local otherwise). Fixed targets and poles follow the parent's translation, rotation and scale, keeping a child rider's targets on a moving platform.
    #[og::unit(m)]
    #[og::worldspace(hook)]
    pub target: Vector3,
    /// A point the middle joint bends towards (two-bone); the zero vector keeps the animated bend.
    #[og::unit(m)]
    #[og::worldspace(hook)]
    pub pole: Vector3,
    /// What `target` and `pole` are relative to: world (the frame the skeleton entity's og.Transform is in, so its parent's frame for a child entity, not true world) or model.
    pub space: IkSpace,
    /// How much of the solved rotation is applied (0 = the animated pose, 1 = fully solved).
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::tunable]
    pub weight: f32,
    /// FABRIK iterations at most.
    #[og::default(10)]
    #[og::min(1)]
    #[og::max(64)]
    pub iterations: u32,
    /// The tip distance (model units) at which the target counts as reached.
    #[og::default(0.001)]
    #[og::min(0)]
    #[og::unit(m)]
    pub tolerance: f32,
    /// Written: the tip is within `tolerance` of the target after solving.
    #[og::readonly]
    pub reached: bool,
    /// Written: the tip's distance from the target after solving, in model units.
    #[og::unit(m)]
    #[og::readonly]
    pub error: f32,
}
```

<sub>Module `anim` line 327</sub>
