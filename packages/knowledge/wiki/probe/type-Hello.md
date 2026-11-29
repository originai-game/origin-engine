<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`probe`](../probe.md) · [index](../index.md)

<a id="type-Hello"></a>

### `Hello` (struct)

The wire's hello: who is speaking.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `engineBuild` | `string` | `""` | — | — | — | Exact source-derived engine build identity (SHA-256); a peer must match it. |
| `substrate` | `string` | `""` | — | — | — | Always `origin-engine`. |
| `engine` | `string` | `""` | — | — | — | `origin-engine <version>`. |
| `ticksPerSecond` | `number` | `0` | — | `hz` | — | The fixed tick rate. |
| `tier` | `RenderBackend` | `"webgpu"` | — | — | — | The renderer backend (RenderCapabilities.backend), which names the reference frames' directory. |
| `build` | `BuildProfile` | `"dev"` | — | — | — | The build configuration. |
| `members` | `readonly string[]` | `[]` | — | — | — | The probe members this build serves. |
| `modules` | `readonly string[]` | `[]` | — | — | — | The engine modules beyond the core, sorted: `destruction`, `motion`, `nav` (with og.ai), `physics`, `story` (with og.flow) and `video`. Every build carries all of them; the web loads each on a game's first call into it. |

```rust
/// The wire's hello: who is speaking.
pub struct Hello {
    /// Exact source-derived engine build identity (SHA-256); a peer must match it.
    pub engineBuild: String,
    /// Always `origin-engine`.
    pub substrate: String,
    /// `origin-engine <version>`.
    pub engine: String,
    /// The fixed tick rate.
    #[og::unit(hz)]
    pub ticksPerSecond: u32,
    /// The renderer backend (RenderCapabilities.backend), which names the reference frames' directory.
    pub tier: RenderBackend,
    /// The build configuration.
    pub build: BuildProfile,
    /// The probe members this build serves.
    pub members: List<String>,
    /// The engine modules beyond the core, sorted: `destruction`, `motion`, `nav` (with og.ai), `physics`, `story` (with og.flow) and `video`. Every build carries all of them; the web loads each on a game's first call into it.
    pub modules: List<String>,
}
```

<sub>Module `probe` line 380</sub>
