<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`platform`](../platform.md) · [index](../index.md)

<a id="type-PlatformHanded"></a>

### `PlatformHanded` (struct)

One thing the host handed the engine, as the engine took it: an entry of og.platform.journal.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `tick` | `number` | `0` | — | `ticks` | — | The world's tick (world.tick) when it was handed; it applies at the next tick's start. |
| `kind` | `string` | `""` | — | — | — | `host` (what answers was attached, or its clock told), `answer`, `notice`, or `shared` (a shared-world event, og_shared_deliver's, without its token). |
| `request` | `number` | `0` | — | — | — | The call an answer answers; 0 for the others. |
| `value` | `WireValue` | `null` | — | — | — | What was handed, with the time the host gave it: the host's info, the answer or the notice. |

```rust
/// One thing the host handed the engine, as the engine took it: an entry of og.platform.journal.
pub struct PlatformHanded {
    /// The world's tick (world.tick) when it was handed; it applies at the next tick's start.
    #[og::unit(ticks)]
    pub tick: f64,
    /// `host` (what answers was attached, or its clock told), `answer`, `notice`, or `shared` (a shared-world event, og_shared_deliver's, without its token).
    pub kind: String,
    /// The call an answer answers; 0 for the others.
    pub request: u32,
    /// What was handed, with the time the host gave it: the host's info, the answer or the notice.
    pub value: WireValue,
}
```

<sub>Module `platform` line 755</sub>
