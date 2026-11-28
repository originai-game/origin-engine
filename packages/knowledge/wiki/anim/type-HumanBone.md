<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`anim`](../anim.md) · [index](../index.md)

<a id="type-HumanBone"></a>

### `HumanBone` (struct)

One standard humanoid bone of a skeleton. The bones, by VRM 1.0 name: hips, spine, chest, upperChest, neck, head, then leftShoulder, leftUpperArm, leftLowerArm, leftHand, the right arm, leftUpperLeg, leftLowerLeg, leftFoot, leftToes and the right leg, then each hand's fingers: leftThumbMetacarpal, leftThumbProximal, leftThumbDistal, leftIndexProximal, leftIndexIntermediate, leftIndexDistal, the same for Middle, Ring and Little, and the right hand's.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `bone` | `string` | `""` | — | — | — | The standard bone, by its VRM 1.0 name (listed above). |
| `node` | `string` | `""` | — | — | — | The skeleton node that is that bone. |

```rust
/// One standard humanoid bone of a skeleton. The bones, by VRM 1.0 name: hips, spine, chest, upperChest, neck, head, then leftShoulder, leftUpperArm, leftLowerArm, leftHand, the right arm, leftUpperLeg, leftLowerLeg, leftFoot, leftToes and the right leg, then each hand's fingers: leftThumbMetacarpal, leftThumbProximal, leftThumbDistal, leftIndexProximal, leftIndexIntermediate, leftIndexDistal, the same for Middle, Ring and Little, and the right hand's.
pub struct HumanBone {
    /// The standard bone, by its VRM 1.0 name (listed above).
    pub bone: String,
    /// The skeleton node that is that bone.
    pub node: String,
}
```

<sub>Module `anim` line 947</sub>
