<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`story`](../story.md) · [index](../index.md)

<a id="type-BarkView"></a>

### `BarkView` (struct)

A bark being said.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `entity` | `Entity` | `0` | — | — | — | Who says it. |
| `dialogue` | `string` | `""` | — | — | — | Its dialogue. |
| `bark` | `string` | `""` | — | — | — | Its id. |
| `seq` | `number` | `0` | — | — | — | The line's number: a new number is a new bark. |
| `key` | `string` | `""` | — | — | — | The line's i18n key. |
| `args` | `WireValue` | `null` | — | — | — | The arguments it was resolved with (evaluated when it was said, world reads included). |
| `text` | `string` | `""` | — | — | — | The line, resolved in the active locale. |
| `spans` | `readonly TextSpan[]` | `[]` | — | — | — | Localized Yarn attributes in Unicode scalar offsets. |
| `speaker` | `SpeakerView` | `{ id: "", name: "", entity: 0, portrait: "", expression: "", side: "" }` | — | — | — | The bark's speaker (entity: who says it). |
| `voice` | `string` | `""` | — | — | — | Its voice clip (empty: none), played as a conversation's. |
| `voiceTicksLeft` | `number` | `0` | — | — | — | Ticks of its voice still to play. |
| `ticksLeft` | `number` | `0` | — | — | — | Ticks it still shows. |
| `priority` | `number` | `0` | — | — | — | Its priority: only a higher one interrupts it. |

```rust
/// A bark being said.
pub struct BarkView {
    /// Who says it.
    pub entity: Entity,
    /// Its dialogue.
    pub dialogue: String,
    /// Its id.
    pub bark: String,
    /// The line's number: a new number is a new bark.
    pub seq: u32,
    /// The line's i18n key.
    pub key: String,
    /// The arguments it was resolved with (evaluated when it was said, world reads included).
    pub args: WireValue,
    /// The line, resolved in the active locale.
    pub text: String,
    /// Localized Yarn attributes in Unicode scalar offsets.
    pub spans: List<TextSpan>,
    /// The bark's speaker (entity: who says it).
    pub speaker: SpeakerView,
    /// Its voice clip (empty: none), played as a conversation's.
    pub voice: String,
    /// Ticks of its voice still to play.
    pub voiceTicksLeft: u32,
    /// Ticks it still shows.
    pub ticksLeft: u32,
    /// Its priority: only a higher one interrupts it.
    pub priority: i32,
}
```

<sub>Module `story` line 345</sub>
