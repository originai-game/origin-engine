<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`probe`](../probe.md) · [index](../index.md)

<a id="type-DesyncDump"></a>

### `DesyncDump` (struct)

The first desync of this peer's lockstep session (og.net), as `dump_desync` writes it.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `desync` | `boolean` | `false` | — | — | — | Whether a desync happened; false lists the ticks compared with each peer so far. |
| `tick` | `number \| null` | `null` | — | — | — | The first divergent tick: og.Time.tick of the two worlds that differ. |
| `local` | `unknown` | `null` | — | — | — | This peer: `{ peer, player, hash }`. |
| `remote` | `unknown` | `null` | — | — | — | The other peer: `{ peer, player, hash }`. |
| `diff` | `unknown` | `null` | — | — | — | What differs: `{ components: [{ entity, component, fields: [{ field, local, remote }] }], entities: { onlyLocal, onlyRemote }, resources, events, blocks, allocator }`, in the local world's entity order; `{ pending }` until the other peer's snapshot arrived. |

```rust
/// The first desync of this peer's lockstep session (og.net), as `dump_desync` writes it.
pub struct DesyncDump {
    /// Whether a desync happened; false lists the ticks compared with each peer so far.
    pub desync: bool,
    /// The first divergent tick: og.Time.tick of the two worlds that differ.
    pub tick: Option<u32>,
    /// This peer: `{ peer, player, hash }`.
    pub local: Json,
    /// The other peer: `{ peer, player, hash }`.
    pub remote: Json,
    /// What differs: `{ components: [{ entity, component, fields: [{ field, local, remote }] }], entities: { onlyLocal, onlyRemote }, resources, events, blocks, allocator }`, in the local world's entity order; `{ pending }` until the other peer's snapshot arrived.
    pub diff: Json,
}
```

<sub>Module `probe` line 947</sub>
