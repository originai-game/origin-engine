<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`webhost`](../webhost.md) · [index](../index.md)

<a id="type-WebLaneCount"></a>

### `WebLaneCount` (struct)

Work split over lanes at one named site.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `calls` | `number` | `0` | — | — | — | Calls split over the pool. |
| `items` | `number` | `0` | — | — | — | Items processed by those calls. |

```rust
/// Work split over lanes at one named site.
pub struct WebLaneCount {
    /// Calls split over the pool.
    pub calls: f64,
    /// Items processed by those calls.
    pub items: f64,
}
```

<sub>Module `webhost` line 50</sub>
