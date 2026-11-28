<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`physics`](../physics.md) · [index](../index.md)

<a id="record-SensorExited"></a>

### `og.SensorExited` (event)

A collider stopped overlapping a sensor, or one of them went away.

Token `og.SensorExited`, registered under the schema name `og.SensorExited`; its value type is `SensorExited`.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `sensor` | `Entity` | `0` | — | — | — | The entity whose collider is the sensor. |
| `other` | `Entity` | `0` | — | — | — | The entity that left it. |

```rust
/// A collider stopped overlapping a sensor, or one of them went away.
#[og::event]
pub struct SensorExited {
    /// The entity whose collider is the sensor.
    pub sensor: Entity,
    /// The entity that left it.
    pub other: Entity,
}
```

<sub>Module `physics` line 389</sub>
