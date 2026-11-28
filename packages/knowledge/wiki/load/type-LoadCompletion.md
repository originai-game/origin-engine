<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`load`](../load.md) · [index](../index.md)

<a id="type-LoadCompletion"></a>

### `LoadCompletion` (struct)

When a host-timed load finished: an uncooked load put in place or a runtime bundle opened. The journal a replay applies again (og.load.completions).

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `kind` | `string` | `""` | — | — | — | `uncooked` (og.load.imageData, gltfData, environmentData), `bundle` (og.load.bundle of another bundle, og.load.pack) or `data` (og.load.data). A journal without kinds holds uncooked loads. |
| `request` | `number` | `0` | — | — | — | The load's number within its kind: 0 for the world's first, then one more for each. |
| `tick` | `number` | `0` | — | `ticks` | — | The world's tick (world.tick) at the boundary it was put in place: the systems of that tick and every later one see og.load.status ready or failed. |
| `ok` | `boolean` | `false` | — | — | — | Whether it was ready (else failed). |
| `integrity` | `string` | `""` | — | — | optional | For `data`: the integrity of the bytes it read (`sha384-<base64>`); for an og.load.pack `bundle`: its cooked manifest's. A replay requires it again; absent otherwise. |

```rust
/// When a host-timed load finished: an uncooked load put in place or a runtime bundle opened. The journal a replay applies again (og.load.completions).
pub struct LoadCompletion {
    /// `uncooked` (og.load.imageData, gltfData, environmentData), `bundle` (og.load.bundle of another bundle, og.load.pack) or `data` (og.load.data). A journal without kinds holds uncooked loads.
    pub kind: String,
    /// The load's number within its kind: 0 for the world's first, then one more for each.
    pub request: u32,
    /// The world's tick (world.tick) at the boundary it was put in place: the systems of that tick and every later one see og.load.status ready or failed.
    #[og::unit(ticks)]
    pub tick: f64,
    /// Whether it was ready (else failed).
    pub ok: bool,
    /// For `data`: the integrity of the bytes it read (`sha384-<base64>`); for an og.load.pack `bundle`: its cooked manifest's. A replay requires it again; absent otherwise.
    #[og::optional]
    pub integrity: String,
}
```

<sub>Module `load` line 867</sub>
