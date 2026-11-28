<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`story`](../story.md) · [index](../index.md)

<a id="record-BarkSaid"></a>

### `og.BarkSaid` (event)

An entity barked (og.story.bark or og.story.ambient): show its line over it with og.story.barks. Sent the tick after it was asked for.

Token `og.BarkSaid`, registered under the schema name `og.BarkSaid`; its value type is `BarkSaid`.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `entity` | `Entity` | `0` | — | — | — | Who barked. |
| `bark` | `string` | `""` | — | — | — | The bark's id in its dialogue. |
| `key` | `string` | `""` | — | — | — | The line's i18n key. |
| `seq` | `number` | `0` | — | — | — | The line's number (BarkView.seq). |

```rust
/// An entity barked (og.story.bark or og.story.ambient): show its line over it with og.story.barks. Sent the tick after it was asked for.
#[og::event]
pub struct BarkSaid {
    /// Who barked.
    pub entity: Entity,
    /// The bark's id in its dialogue.
    pub bark: String,
    /// The line's i18n key.
    pub key: String,
    /// The line's number (BarkView.seq).
    pub seq: u32,
}
```

<sub>Module `story` line 83</sub>
