<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`stream`](../stream.md) · [index](../index.md)

<a id="type-StreamStatus"></a>

### `StreamStatus` (struct)

One streaming group.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `name` | `string` | `""` | — | — | — | Its name. |
| `scene` | `string` | `""` | — | — | — | The scene that declares it. |
| `state` | `StreamState` | `"unloaded"` | — | — | — | Where it is. |
| `ready` | `boolean` | `false` | — | — | — | Presentation only, nondeterministic. True when resident, all model/proxy textures are prepared and their fade-in has finished; cell groups include shared-group models and ordinary sub-scenes, not nested cells. Not saved or hashed. Never drive gameplay, ticks or simulation with this value. |
| `wanted` | `boolean` | `false` | — | — | — | Whether its trigger or a request wants it now. |
| `requested` | `boolean` | `false` | — | — | — | Whether og.stream.request asked for it (until og.stream.release). |
| `priority` | `number` | `0` | — | — | — | Higher loads first and is evicted last. |
| `trigger` | `string` | `""` | — | — | — | manual, distance, volume or cell. |
| `memory` | `number` | `0` | — | `bytes` | — | What its assets take once loaded, in bytes. |
| `bytes` | `number` | `0` | — | `bytes` | — | Its pack's size, in bytes. |
| `received` | `number` | `0` | — | `bytes` | — | Bytes of its pack received: as they arrive while loading (on the web, from the fetch's body), its size once resident, 0 otherwise. |
| `progress` | `number` | `0` | 0 … 1 | — | — | received over bytes, 0 to 1: 1 once resident. For a loading screen's bar; never decide a tick on it in a networked game. |
| `assets` | `readonly string[]` | `[]` | — | — | — | Its asset ids. |
| `reason` | `string` | `""` | — | — | — | Why it is queued or failed; empty otherwise. |
| `since` | `number` | `0` | — | — | — | The tick of its last change. |
| `loads` | `number` | `0` | — | — | — | How many times it became resident. |
| `kept` | `number` | `0` | — | `bytes` | — | The bytes of its assets kept for the frame after it unloaded (counted in StreamBudget.used until let go); 0 otherwise. |

```rust
/// One streaming group.
pub struct StreamStatus {
    /// Its name.
    pub name: String,
    /// The scene that declares it.
    pub scene: String,
    /// Where it is.
    pub state: StreamState,
    /// Presentation only, nondeterministic. True when resident, all model/proxy textures are prepared and their fade-in has finished; cell groups include shared-group models and ordinary sub-scenes, not nested cells. Not saved or hashed. Never drive gameplay, ticks or simulation with this value.
    pub ready: bool,
    /// Whether its trigger or a request wants it now.
    pub wanted: bool,
    /// Whether og.stream.request asked for it (until og.stream.release).
    pub requested: bool,
    /// Higher loads first and is evicted last.
    pub priority: i32,
    /// manual, distance, volume or cell.
    pub trigger: String,
    /// What its assets take once loaded, in bytes.
    #[og::unit(bytes)]
    pub memory: f64,
    /// Its pack's size, in bytes.
    #[og::unit(bytes)]
    pub bytes: f64,
    /// Bytes of its pack received: as they arrive while loading (on the web, from the fetch's body), its size once resident, 0 otherwise.
    #[og::unit(bytes)]
    pub received: f64,
    /// received over bytes, 0 to 1: 1 once resident. For a loading screen's bar; never decide a tick on it in a networked game.
    #[og::min(0)]
    #[og::max(1)]
    pub progress: f32,
    /// Its asset ids.
    pub assets: List<String>,
    /// Why it is queued or failed; empty otherwise.
    pub reason: String,
    /// The tick of its last change.
    pub since: f64,
    /// How many times it became resident.
    pub loads: u32,
    /// The bytes of its assets kept for the frame after it unloaded (counted in StreamBudget.used until let go); 0 otherwise.
    #[og::unit(bytes)]
    pub kept: f64,
}
```

<sub>Module `stream` line 102</sub>
