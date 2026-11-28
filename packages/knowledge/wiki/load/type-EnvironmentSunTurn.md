<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`load`](../load.md) · [index](../index.md)

<a id="type-EnvironmentSunTurn"></a>

### `EnvironmentSunTurn` (struct)

The Environment.rotation og.load.environmentSunRotation answered, and where the map's sun stands after it.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `rotation` | `number` | `0` | — | — | — | The Environment.rotation to set, in radians about +Y (-pi to pi); pass the same to og.load.environmentSun for the DirectionalLight. |
| `direction` | `Vector3` | `{ x: 0, y: 0, z: 0 }` | — | — | — | The world-space unit direction towards the sun after the turn: og.load.environmentSun's direction at `rotation`. |
| `elevation` | `number` | `0` | — | — | — | The sun's elevation above the horizon in radians, which is the map's own: a turn about +Y never changes it, so a sun lower or higher than wanted needs another sky. |

```rust
/// The Environment.rotation og.load.environmentSunRotation answered, and where the map's sun stands after it.
pub struct EnvironmentSunTurn {
    /// The Environment.rotation to set, in radians about +Y (-pi to pi); pass the same to og.load.environmentSun for the DirectionalLight.
    pub rotation: f32,
    /// The world-space unit direction towards the sun after the turn: og.load.environmentSun's direction at `rotation`.
    pub direction: Vector3,
    /// The sun's elevation above the horizon in radians, which is the map's own: a turn about +Y never changes it, so a sun lower or higher than wanted needs another sky.
    pub elevation: f32,
}
```

<sub>Module `load` line 442</sub>
