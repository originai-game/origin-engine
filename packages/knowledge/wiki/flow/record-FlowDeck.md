<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`flow`](../flow.md) · [index](../index.md)

<a id="record-FlowDeck"></a>

### `og.FlowDeck` (component)

An entity og.flow plays segments on, with an og.Timeline, an og.VideoPlayer (its `wait` set) and an og.AudioSource. The flow's current deck plays; the others hold a segment it may cut to, paused at its first frame.

Token `og.FlowDeck`, registered under the schema name `og.FlowDeck`; its value type is `FlowDeck`.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `flow` | `Entity` | `0` | — | — | read only | Its flow. |
| `node` | `number` | `0` | — | — | read only | The flow node whose segment it holds (its id, as og.Flow.node); 0: none. |

```rust
/// An entity og.flow plays segments on, with an og.Timeline, an og.VideoPlayer (its `wait` set) and an og.AudioSource. The flow's current deck plays; the others hold a segment it may cut to, paused at its first frame.
#[og::component]
pub struct FlowDeck {
    /// Its flow.
    #[og::readonly]
    pub flow: Entity,
    /// The flow node whose segment it holds (its id, as og.Flow.node); 0: none.
    #[og::readonly]
    pub node: u32,
}
```

<sub>Module `flow` line 91</sub>
