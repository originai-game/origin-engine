<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`probe`](../probe.md) · [index](../index.md)

<a id="type-BuildProfile"></a>

### `BuildProfile` (enum)

The build configuration; publish builds keep only the player-facing probe members.

A string: one of the variants below. The zero value is `"dev"`.

| Variant | Doc |
|---|---|
| `"dev"` | A development build: every member, the command channel, dumps. |
| `"release"` | An optimised build with every member. |
| `"publish"` | A published game: hello, tick, state, pick, entity, input and capture only. |

```rust
/// The build configuration; publish builds keep only the player-facing probe members.
pub enum BuildProfile {
    /// A development build: every member, the command channel, dumps.
    dev,
    /// An optimised build with every member.
    release,
    /// A published game: hello, tick, state, pick, entity, input and capture only.
    publish,
}
```

<sub>Module `probe` line 382</sub>
