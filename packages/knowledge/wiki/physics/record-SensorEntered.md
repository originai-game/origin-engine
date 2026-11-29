<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`physics`](../physics.md) · [index](../index.md)

<a id="record-SensorEntered"></a>

### `og.SensorEntered` (event)

A collider started overlapping a sensor: something walked into a trigger area (a pressure plate, a pickup, a zone that starts a cutscene). A sensor is an og.Collider with `sensor` set; it reports overlaps and pushes nothing.

Also known as: trigger enter, OnTriggerEnter, Godot Area2D body_entered, Unreal OnComponentBeginOverlap, trigger volume, zone entered

Token `og.SensorEntered`, registered under the schema name `og.SensorEntered`; its value type is `SensorEntered`.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `sensor` | `Entity` | `0` | — | — | — | The entity whose collider is the sensor. |
| `other` | `Entity` | `0` | — | — | — | The entity that entered it. |

```rust
/// A collider started overlapping a sensor: something walked into a trigger area (a pressure plate, a pickup, a zone that starts a cutscene). A sensor is an og.Collider with `sensor` set; it reports overlaps and pushes nothing.
#[og::aliases(
    "trigger enter, OnTriggerEnter, Godot Area2D body_entered, Unreal OnComponentBeginOverlap, trigger volume, zone entered"
)]
#[og::event]
pub struct SensorEntered {
    /// The entity whose collider is the sensor.
    pub sensor: Entity,
    /// The entity that entered it.
    pub other: Entity,
}
```

<sub>Module `physics` line 382</sub>
