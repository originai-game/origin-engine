<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`audio`](../audio.md) · [index](../index.md)

<a id="type-AudioBus"></a>

### `AudioBus` (enum)

The bus a source plays on; every bus passes through master.

A string: one of the variants below. The zero value is `"master"`.

| Variant | Doc |
|---|---|
| `"master"` | The master bus: what every bus passes through. |
| `"music"` | Music. |
| `"sfx"` | Sound effects. |
| `"ui"` | Interface sounds. |

```rust
/// The bus a source plays on; every bus passes through master.
pub enum AudioBus {
    /// The master bus: what every bus passes through.
    master,
    /// Music.
    music,
    /// Sound effects.
    sfx,
    /// Interface sounds.
    ui,
}
```

<sub>Module `audio` line 23</sub>
