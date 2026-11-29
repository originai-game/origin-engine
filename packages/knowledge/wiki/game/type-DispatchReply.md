<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`game`](../game.md) · [index](../index.md)

<a id="type-DispatchReply"></a>

### `DispatchReply` (struct)

A callback's result, transported as OGWire on every host.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `ok` | `boolean` | `false` | — | — | — | Whether the callback returned normally. |
| `value` | `WireValue` | `null` | — | — | — | Facts, a condition's boolean, or null for a void callback. |
| `reason` | `string` | `""` | — | — | — | The thrown error, including its stack when available. |

```rust
/// A callback's result, transported as OGWire on every host.
pub struct DispatchReply {
    /// Whether the callback returned normally.
    pub ok: bool,
    /// Facts, a condition's boolean, or null for a void callback.
    pub value: WireValue,
    /// The thrown error, including its stack when available.
    pub reason: String,
}
```

<sub>Module `game` line 4</sub>
