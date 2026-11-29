<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`probe`](../probe.md) · [index](../index.md)

<a id="type-DescribedJoint"></a>

### `DescribedJoint` (struct)

One joint of a described skeleton, projected from its posed node through the frame's camera.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `name` | `string` | `""` | — | — | — | Its humanoid role when og.anim.humanoid recognises the rig (VRM names: hips, spine, chest, neck, head, leftUpperArm, leftHand, leftUpperLeg, leftFoot, rightFoot ...), else its node's name. |
| `point` | `ScreenPoint` | `{ x: 0, y: 0 }` | — | — | — | Where it lands on the surface; outside the surface when off screen. |
| `depth` | `number` | `0` | — | `m` | — | From the camera along the view; negative behind it. |
| `visible` | `boolean` | `false` | — | — | — | On the surface, in front of the camera, and hidden by nothing else drawn or by opaque UI (its own skeleton's surface never hides it). |

```rust
/// One joint of a described skeleton, projected from its posed node through the frame's camera.
pub struct DescribedJoint {
    /// Its humanoid role when og.anim.humanoid recognises the rig (VRM names: hips, spine, chest, neck, head, leftUpperArm, leftHand, leftUpperLeg, leftFoot, rightFoot ...), else its node's name.
    pub name: String,
    /// Where it lands on the surface; outside the surface when off screen.
    pub point: ScreenPoint,
    /// From the camera along the view; negative behind it.
    #[og::unit(m)]
    pub depth: f32,
    /// On the surface, in front of the camera, and hidden by nothing else drawn or by opaque UI (its own skeleton's surface never hides it).
    pub visible: bool,
}
```

<sub>Module `probe` line 1085</sub>
