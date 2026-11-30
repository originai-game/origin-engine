<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`game`](../game.md) · [index](../index.md)

<a id="type-ResourceCopy"></a>

### `ResourceCopy` (struct)

A packed native resource memory copy and the layout it was read under.

The envelope is OGWire; bytes are opaque native storage, not another value format.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `epoch` | `number` | `0` | — | — | — | Live layout mutation counter used to refuse stale writes. |
| `bytes` | `Uint8Array` | — | — | — | — | The resource's packed native memory. |

```rust
/// A packed native resource memory copy and the layout it was read under.
/// The envelope is OGWire; bytes are opaque native storage, not another value format.
pub struct ResourceCopy {
    /// Live layout mutation counter used to refuse stale writes.
    pub epoch: u32,
    /// The resource's packed native memory.
    pub bytes: Uint8Array,
}
```

<sub>Module `game` line 640</sub>
