<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`probe`](../probe.md) · [index](../index.md)

<a id="type-DumpResult"></a>

### `DumpResult` (union)

A dump, tagged by its kind.

Tagged by `kind`.

| Case | Payload | Doc |
|---|---|---|
| `kind: "world"` | [`WorldDump`](../probe/type-WorldDump.md#type-WorldDump) | The world dump. |
| `kind: "entity"` | [`EntityDump`](../probe/type-EntityDump.md#type-EntityDump) | An entity dump. |
| `kind: "ui"` | [`UiDump`](../probe/type-UiDump.md#type-UiDump) | The UI dump. |
| `kind: "desync"` | [`DesyncDump`](../probe/type-DesyncDump.md#type-DesyncDump) | The desync dump. |
| `kind: "drawn"` | [`DrawnDump`](../probe/type-DrawnDump.md#type-DrawnDump) | The cull record. |
| `kind: "layers"` | [`LayersDump`](../probe/type-LayersDump.md#type-LayersDump) | The UI layer stack (`ui:layers`). |
| `kind: "motion"` | [`MotionDump`](../probe/type-MotionDump.md#type-MotionDump) | The UI motion (`ui:motion`). |
| `kind: "subsystem"` | [`SubsystemDump`](../probe/type-SubsystemDump.md#type-SubsystemDump) | A registered subsystem dump, by its name. |

```rust
/// A dump, tagged by its kind.
#[og::union(tag = "kind")]
pub enum DumpResult {
    /// The world dump.
    world(WorldDump),
    /// An entity dump.
    entity(EntityDump),
    /// The UI dump.
    ui(UiDump),
    /// The desync dump.
    desync(DesyncDump),
    /// The cull record.
    drawn(DrawnDump),
    /// The UI layer stack (`ui:layers`).
    layers(LayersDump),
    /// The UI motion (`ui:motion`).
    motion(MotionDump),
    /// A registered subsystem dump, by its name.
    subsystem(SubsystemDump),
}
```

<sub>Module `probe` line 1004</sub>
