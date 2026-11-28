<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`anim`](../anim.md) · [index](../index.md)

<a id="record-FlipbookEvent"></a>

### `og.FlipbookEvent` (event)

A flipbook entered a frame its clip names in an `event` line (`event 2 "step"`): footsteps, the frame a hit lands, a pickup's sparkle. Read in the tick after, like every event; a clip started at 0 fires its first frame's events.

Token `og.FlipbookEvent`, registered under the schema name `og.FlipbookEvent`; its value type is `FlipbookEvent`.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `entity` | `Entity` | `0` | — | — | — | The entity with the og.Flipbook. |
| `clip` | `number` | `0` | — | — | — | The clip index. |
| `frame` | `number` | `0` | — | — | — | The clip frame entered. |
| `name` | `string` | `""` | — | — | — | The event's name (at most 63 bytes). |

```rust
/// A flipbook entered a frame its clip names in an `event` line (`event 2 "step"`): footsteps, the frame a hit lands, a pickup's sparkle. Read in the tick after, like every event; a clip started at 0 fires its first frame's events.
#[og::event]
pub struct FlipbookEvent {
    /// The entity with the og.Flipbook.
    pub entity: Entity,
    /// The clip index.
    pub clip: u32,
    /// The clip frame entered.
    pub frame: u32,
    /// The event's name (at most 63 bytes).
    pub name: String,
}
```

<sub>Module `anim` line 1086</sub>
