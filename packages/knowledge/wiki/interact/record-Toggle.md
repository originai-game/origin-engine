<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`interact`](../interact.md) · [index](../index.md)

<a id="record-Toggle"></a>

### `og.Toggle` (component)

Something on or off: using it (og.Interactable) flips `on`; a `plate` is on exactly while its entity's sensor collider holds anything (og.physics.sensorContents), and using it does nothing. An og.Door with this as its `toggle` follows it.

Also known as: lever, switch, button, pressure plate, floor switch, on off

Token `og.Toggle`, registered under the schema name `og.Toggle`; its value type is `Toggle`.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `on` | `boolean` | `false` | — | — | — | Whether it is on. |
| `plate` | `boolean` | `false` | — | — | — | On while anything is inside its sensor (an og.Collider with `sensor` on its entity). |

```rust
/// Something on or off: using it (og.Interactable) flips `on`; a `plate` is on exactly while its entity's sensor collider holds anything (og.physics.sensorContents), and using it does nothing. An og.Door with this as its `toggle` follows it.
#[og::aliases("lever, switch, button, pressure plate, floor switch, on off")]
#[og::component]
pub struct Toggle {
    /// Whether it is on.
    pub on: bool,
    /// On while anything is inside its sensor (an og.Collider with `sensor` on its entity).
    pub plate: bool,
}
```

<sub>Module `interact` line 104</sub>
