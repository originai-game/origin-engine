<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`audio`](../audio.md) · [index](../index.md)

<a id="record-MusicBeat"></a>

### `og.MusicBeat` (event)

A beat of a Music clock, sent in the tick whose interval holds it (systems read it the tick after).

Token `og.MusicBeat`, registered under the schema name `og.MusicBeat`; its value type is `MusicBeat`.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `entity` | `Entity` | `0` | — | — | — | The entity with the Music. |
| `bar` | `number` | `0` | — | — | — | The bar, from 1. |
| `beat` | `number` | `0` | — | — | — | The beat in the bar, from 1 (1 is the bar line). |
| `time` | `number` | `0` | — | — | — | Its world time. |

```rust
/// A beat of a Music clock, sent in the tick whose interval holds it (systems read it the tick after).
#[og::event]
pub struct MusicBeat {
    /// The entity with the Music.
    pub entity: Entity,
    /// The bar, from 1.
    pub bar: u32,
    /// The beat in the bar, from 1 (1 is the bar line).
    pub beat: u32,
    /// Its world time.
    pub time: f64,
}
```

<sub>Module `audio` line 715</sub>
