<!-- Generated from crates/og-api/api.ogt by `og api gen`. Do not edit: `og api check` fails on any difference; change api.ogt and regenerate. -->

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

```ogt
struct Hello {
  doc "The wire's hello: who is speaking."
  field engineBuild String "Exact source-derived engine build identity (SHA-256); a peer must match it."
  field substrate String "Always `origin-engine`."
  field engine String "`origin-engine <version>`."
  field ticksPerSecond u32 "The fixed tick rate." {
    unit hz
  }
  field tier RenderBackend "The renderer backend (RenderCapabilities.backend), which names the reference frames' directory."
  field build BuildProfile "The build configuration."
  field members List.String "The probe members this build serves."
  field modules List.String "The engine modules beyond the core, sorted: `destruction`, `motion`, `nav` (with og.ai), `physics`, `story` (with og.flow) and `video`. Every build carries all of them; the web loads each on a game's first call into it."
}
```

<sub>Module `probe` line 160</sub>
