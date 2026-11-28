<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`story`](../story.md) · [index](../index.md)

<a id="type-AmbientDesc"></a>

### `AmbientDesc` (desc struct)

An entity that barks on its own.

A desc: every field may be omitted and takes its default; `{}` is valid.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `entity` | `Entity` | `0` | — | — | — | Who barks. |
| `topic` | `string` | `""` | — | — | — | The topic it asks for. |
| `dialogue` | `string` | `""` | — | — | — | Only this dialogue's barks (empty: any). |
| `everyTicks` | `number` | `600` | — | — | — | Ticks between asks (0 stops it). |
| `jitterTicks` | `number` | `0` | — | — | — | Up to this many ticks more each time, drawn on the story's stream. |

```rust
/// An entity that barks on its own.
#[og::desc]
pub struct AmbientDesc {
    /// Who barks.
    pub entity: Entity,
    /// The topic it asks for.
    pub topic: String,
    /// Only this dialogue's barks (empty: any).
    pub dialogue: String,
    /// Ticks between asks (0 stops it).
    #[og::default(600)]
    pub everyTicks: u32,
    /// Up to this many ticks more each time, drawn on the story's stream.
    pub jitterTicks: u32,
}
```

<sub>Module `story` line 329</sub>
