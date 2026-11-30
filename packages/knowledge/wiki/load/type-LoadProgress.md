<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`load`](../load.md) · [index](../index.md)

<a id="type-LoadProgress"></a>

### `LoadProgress` (struct)

How far a load has arrived (og.load.progress).

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `status` | `LoadStatus` | `"pending"` | — | — | — | Where it is. |
| `received` | `number` | `0` | — | `bytes` | — | Bytes received so far of what it fetches (a bundle: its manifest). |
| `bytes` | `number` | `0` | — | `bytes` | — | Bytes it fetches in all, once the host knows (0 before the first response). |
| `fraction` | `number` | `0` | 0 … 1 | — | — | received over bytes, 0 to 1; 1 once ready, 0 when failed or not known yet. |

```rust
/// How far a load has arrived (og.load.progress).
pub struct LoadProgress {
    /// Where it is.
    pub status: LoadStatus,
    /// Bytes received so far of what it fetches (a bundle: its manifest).
    #[og::unit(bytes)]
    pub received: f64,
    /// Bytes it fetches in all, once the host knows (0 before the first response).
    #[og::unit(bytes)]
    pub bytes: f64,
    /// received over bytes, 0 to 1; 1 once ready, 0 when failed or not known yet.
    #[og::min(0)]
    #[og::max(1)]
    pub fraction: f32,
}
```

<sub>Module `load` line 283</sub>
