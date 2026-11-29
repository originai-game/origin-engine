<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`probe`](../probe.md) · [index](../index.md)

<a id="type-SubsystemDump"></a>

### `SubsystemDump` (struct)

A dump a subsystem registered (`physics`, `render`, `audio`, ...), as its `dump_<name>` command writes it.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `name` | `string` | `""` | — | — | — | The dump's name, as DumpDesc.what named it. |
| `data` | `WireValue` | `null` | — | — | — | What the subsystem reported; its shape is the subsystem's. |

```rust
/// A dump a subsystem registered (`physics`, `render`, `audio`, ...), as its `dump_<name>` command writes it.
pub struct SubsystemDump {
    /// The dump's name, as DumpDesc.what named it.
    pub name: String,
    /// What the subsystem reported; its shape is the subsystem's.
    pub data: WireValue,
}
```

<sub>Module `probe` line 996</sub>
