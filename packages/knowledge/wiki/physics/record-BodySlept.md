<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`physics`](../physics.md) · [index](../index.md)

<a id="record-BodySlept"></a>

### `og.BodySlept` (event)

A body fell asleep during the tick (Physics.sleepTicks), with every dynamic body it touches; sent in entity order. Stop a rolling sound, settle a pile's debris.

Token `og.BodySlept`, registered under the schema name `og.BodySlept`; its value type is `BodySlept`.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `entity` | `Entity` | `0` | — | — | — | The body's entity. |

```rust
/// A body fell asleep during the tick (Physics.sleepTicks), with every dynamic body it touches; sent in entity order. Stop a rolling sound, settle a pile's debris.
#[og::event]
pub struct BodySlept {
    /// The body's entity.
    pub entity: Entity,
}
```

<sub>Module `physics` line 440</sub>
