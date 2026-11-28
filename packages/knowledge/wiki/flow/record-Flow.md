<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`flow`](../flow.md) · [index](../index.md)

<a id="record-Flow"></a>

### `og.Flow` (component)

A flow og.flow.start made: the conversation it paces and its decks. og.flow writes it; read og.flow.view.

Token `og.Flow`, registered under the schema name `og.Flow`; its value type is `Flow`.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `conversation` | `number` | `0` | — | — | read only | Its og.story conversation. |
| `decks` | `number` | `0` | — | — | read only | Its decks. |
| `current` | `Entity` | `0` | — | — | read only | The deck playing now (an og.FlowDeck). |
| `node` | `number` | `0` | — | — | read only | The flow node playing, as its id (a hash of its title; og.flow.view names it); 0 before the first. |
| `pending` | `number` | `-1` | — | — | read only | The choice taken in the window (ChoiceView.index); -1: none yet. |
| `window` | `number` | `0` | — | — | read only | 0 closed, 1 open (choices shown), 2 locked (past flow.lock: the cut takes pending, else the default). |
| `paused` | `boolean` | `false` | — | — | read only | Held by og.flow.pause (or FlowStartDesc.paused) until og.flow.play. |
| `chapter` | `number` | `0` | — | — | read only | The node of the last chapter entered (its id, as `node`); 0: none. |
| `ended` | `boolean` | `false` | — | — | read only | The last segment played to its cut and the conversation ended. |
| `held` | `boolean` | `false` | — | — | read only | The segment playing stopped at its `flow.hold` marker: it waits for og.flow.advance (or a choice), its window open without time running out. |
| `previous` | `Entity` | `0` | — | — | read only | The deck dissolving out (`og-flow-dissolve`), playing on under the current one; 0: none. |
| `dissolve` | `number` | `0` | — | — | read only | The dissolve's length, ticks. |
| `dissolveLeft` | `number` | `0` | — | — | read only | Ticks left of the dissolve; 0: none. |
| `qte` | `readonly number[]` | `[]` | — | — | a list of at most 8 `u32` (`List.u32.8`): reads a frozen copy, writes a whole array, read only | Per choice (ChoiceView.index, the first 8): a quick-time event's progress this window, ticks held, presses or timing tick. |
| `qteState` | `readonly number[]` | `[]` | — | — | a list of at most 8 `u32` (`List.u32.8`): reads a frozen copy, writes a whole array, read only | Per choice (first 8): QTE bitflags and sub-step state (fresh-press latch, sequence step, result grade). |
| `speed` | `number` | `1` | 0.25 … 4 | — | read only | Playback speed set by og.flow.setSpeed (1: normal). |
| `looping` | `boolean` | `false` | — | — | read only | True while holding inside the segment's `flow.loopStart`..`flow.loopEnd` idle loop. |

```rust
/// A flow og.flow.start made: the conversation it paces and its decks. og.flow writes it; read og.flow.view.
#[og::component]
pub struct Flow {
    /// Its og.story conversation.
    #[og::readonly]
    pub conversation: u32,
    /// Its decks.
    #[og::readonly]
    pub decks: u32,
    /// The deck playing now (an og.FlowDeck).
    #[og::readonly]
    pub current: Entity,
    /// The flow node playing, as its id (a hash of its title; og.flow.view names it); 0 before the first.
    #[og::readonly]
    pub node: u32,
    /// The choice taken in the window (ChoiceView.index); -1: none yet.
    #[og::default(-1)]
    #[og::readonly]
    pub pending: i32,
    /// 0 closed, 1 open (choices shown), 2 locked (past flow.lock: the cut takes pending, else the default).
    #[og::readonly]
    pub window: u32,
    /// Held by og.flow.pause (or FlowStartDesc.paused) until og.flow.play.
    #[og::readonly]
    pub paused: bool,
    /// The node of the last chapter entered (its id, as `node`); 0: none.
    #[og::readonly]
    pub chapter: u32,
    /// The last segment played to its cut and the conversation ended.
    #[og::readonly]
    pub ended: bool,
    /// The segment playing stopped at its `flow.hold` marker: it waits for og.flow.advance (or a choice), its window open without time running out.
    #[og::readonly]
    pub held: bool,
    /// The deck dissolving out (`og-flow-dissolve`), playing on under the current one; 0: none.
    #[og::readonly]
    pub previous: Entity,
    /// The dissolve's length, ticks.
    #[og::readonly]
    pub dissolve: u32,
    /// Ticks left of the dissolve; 0: none.
    #[og::readonly]
    pub dissolveLeft: u32,
    /// Per choice (ChoiceView.index, the first 8): a quick-time event's progress this window, ticks held, presses or timing tick.
    #[og::readonly]
    pub qte: List<u32, 8>,
    /// Per choice (first 8): QTE bitflags and sub-step state (fresh-press latch, sequence step, result grade).
    #[og::readonly]
    pub qteState: List<u32, 8>,
    /// Playback speed set by og.flow.setSpeed (1: normal).
    #[og::default(1)]
    #[og::min(0.25)]
    #[og::max(4)]
    #[og::readonly]
    pub speed: f32,
    /// True while holding inside the segment's `flow.loopStart`..`flow.loopEnd` idle loop.
    #[og::readonly]
    pub looping: bool,
}
```

<sub>Module `flow` line 31</sub>
