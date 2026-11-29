<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`game`](../game.md) · [index](../index.md)

<a id="type-EnginePerfSite"></a>

### `EnginePerfSite` (struct)

GPU traffic at one call site.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `kind` | `string` | `""` | — | — | — | Traffic kind. |
| `site` | `string` | `""` | — | — | — | Source call site. |
| `count` | `number` | `0` | — | — | — | Calls counted. |
| `bytes` | `number` | `0` | — | — | — | Bytes transferred or allocated. |
| `ms` | `number` | `0` | — | — | — | Milliseconds taken. |
| `firstFrame` | `number` | `0` | — | — | — | First frame observed. |
| `lastFrame` | `number` | `0` | — | — | — | Last frame observed. |
| `late` | `boolean` | `false` | — | — | — | Work continued after the first frames. |

```rust
/// GPU traffic at one call site.
pub struct EnginePerfSite {
    /// Traffic kind.
    pub kind: String,
    /// Source call site.
    pub site: String,
    /// Calls counted.
    pub count: f64,
    /// Bytes transferred or allocated.
    pub bytes: f64,
    /// Milliseconds taken.
    pub ms: f64,
    /// First frame observed.
    pub firstFrame: f64,
    /// Last frame observed.
    pub lastFrame: f64,
    /// Work continued after the first frames.
    pub late: bool,
}
```

<sub>Module `game` line 279</sub>
