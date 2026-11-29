<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`story`](../story.md) · [index](../index.md)

<a id="type-DialogueView"></a>

### `DialogueView` (struct)

What a conversation shows now: the line in full (the dialogue box paces its own reveal), its speaker and the choices, if it waits on them.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `conversation` | `number` | `0` | — | — | — | The conversation. |
| `node` | `string` | `""` | — | — | — | The node it is in. |
| `seq` | `number` | `0` | — | — | — | Counts lines shown across the story: a new number is a new line, even when a node repeats. |
| `seen` | `boolean` | `false` | — | — | — | The line had been read before it was shown (skip-read, a dimmed backlog); og.story.reset keeps what was read. |
| `key` | `string` | `""` | — | — | — | The line's i18n key. |
| `args` | `WireValue` | `null` | — | — | — | The arguments it was resolved with (evaluated when it was shown). |
| `text` | `string` | `""` | — | — | — | The line, resolved in the active locale. |
| `spans` | `readonly TextSpan[]` | `[]` | — | — | — | Localized Yarn attributes in Unicode scalar offsets. The character span covers the full Speaker: prefix, including its whitespace. |
| `voice` | `string` | `""` | — | — | — | Its voice clip's asset path (empty: none). og.story plays it on its own entity (an og.AudioSource on the sfx bus) from the tick after the line is shown, and stops it when the line moves on. |
| `voiceTicks` | `number` | `0` | — | — | — | The voice's length in ticks (0: no voice, or one that did not load). |
| `voiceTicksLeft` | `number` | `0` | — | — | — | Ticks of the voice still to play: voiceTicks until it starts, 0 once it has ended (advance then, for auto-advance). |
| `speaker` | `SpeakerView` | `{ id: "", name: "", entity: 0, portrait: "", expression: "", side: "" }` | — | — | — | Who says it. |
| `shot` | `string` | `""` | — | — | — | The camera shot it is shown in: its `shot`, else its node's (a virtual camera's entity name or a cast role); empty: none. While it shows, og.story makes that og.VirtualCamera og.CameraBrain.solo, and hands the game's own solo back when no line has a shot. |
| `choices` | `readonly ChoiceView[]` | `[]` | — | — | — | The choices, when it waits on them; empty while a line waits for og.story.advance. |
| `timer` | `TimerView \| null` | `null` | — | — | — | The choice timer, while it runs. |
| `lastCheck` | `RollView \| null` | `null` | — | — | — | The last active check this conversation rolled. |
| `held` | `boolean` | `false` | — | — | — | It holds on entering its node (StartDesc.hold): og.story.advance runs the node; no line and no choices are shown until then. |
| `ended` | `boolean` | `false` | — | — | — | The conversation has ended (the view keeps its last line). |

```rust
/// What a conversation shows now: the line in full (the dialogue box paces its own reveal), its speaker and the choices, if it waits on them.
pub struct DialogueView {
    /// The conversation.
    pub conversation: u32,
    /// The node it is in.
    pub node: String,
    /// Counts lines shown across the story: a new number is a new line, even when a node repeats.
    pub seq: u32,
    /// The line had been read before it was shown (skip-read, a dimmed backlog); og.story.reset keeps what was read.
    pub seen: bool,
    /// The line's i18n key.
    pub key: String,
    /// The arguments it was resolved with (evaluated when it was shown).
    pub args: WireValue,
    /// The line, resolved in the active locale.
    pub text: String,
    /// Localized Yarn attributes in Unicode scalar offsets. The character span covers the full Speaker: prefix, including its whitespace.
    pub spans: List<TextSpan>,
    /// Its voice clip's asset path (empty: none). og.story plays it on its own entity (an og.AudioSource on the sfx bus) from the tick after the line is shown, and stops it when the line moves on.
    pub voice: String,
    /// The voice's length in ticks (0: no voice, or one that did not load).
    pub voiceTicks: u32,
    /// Ticks of the voice still to play: voiceTicks until it starts, 0 once it has ended (advance then, for auto-advance).
    pub voiceTicksLeft: u32,
    /// Who says it.
    pub speaker: SpeakerView,
    /// The camera shot it is shown in: its `shot`, else its node's (a virtual camera's entity name or a cast role); empty: none. While it shows, og.story makes that og.VirtualCamera og.CameraBrain.solo, and hands the game's own solo back when no line has a shot.
    pub shot: String,
    /// The choices, when it waits on them; empty while a line waits for og.story.advance.
    pub choices: List<ChoiceView>,
    /// The choice timer, while it runs.
    pub timer: Option<TimerView>,
    /// The last active check this conversation rolled.
    pub lastCheck: Option<RollView>,
    /// It holds on entering its node (StartDesc.hold): og.story.advance runs the node; no line and no choices are shown until then.
    pub held: bool,
    /// The conversation has ended (the view keeps its last line).
    pub ended: bool,
}
```

<sub>Module `story` line 218</sub>
