<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`net`](../net.md) · [index](../index.md)

<a id="record-Desync"></a>

### `og.Desync` (event)

This peer's world and another's differ: sent once, at the start of the tick after the hashes showed it. The probe's `desync` dump (`dump_desync`) names the component and field that differ, once the other peer's snapshot of that tick arrived.

Also known as: desync, out of sync, divergence, hash mismatch, simulation drift

Token `og.Desync`, registered under the schema name `og.Desync`; its value type is `Desync`.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `tick` | `number` | `0` | — | — | — | The first divergent tick: the world after it differs (og.Time.tick of the snapshots compared). |
| `peer` | `number` | `0` | — | — | — | The first peer whose world differs from this one. |
| `peers` | `number` | `0` | — | — | — | How many peers' worlds differ from this one. |

```rust
/// This peer's world and another's differ: sent once, at the start of the tick after the hashes showed it. The probe's `desync` dump (`dump_desync`) names the component and field that differ, once the other peer's snapshot of that tick arrived.
#[og::aliases("desync, out of sync, divergence, hash mismatch, simulation drift")]
#[og::event]
pub struct Desync {
    /// The first divergent tick: the world after it differs (og.Time.tick of the snapshots compared).
    pub tick: u32,
    /// The first peer whose world differs from this one.
    pub peer: u32,
    /// How many peers' worlds differ from this one.
    pub peers: u32,
}
```

<sub>Module `net` line 95</sub>
