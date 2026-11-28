<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`platform`](../platform.md) · [index](../index.md)

<a id="fn-aiMark"></a>

### `og.platform.aiMark`

Disclose AI-generated content the game shows.

```ts
og.platform.aiMark(world: World, desc?: AiMarkDesc): Result<number>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world. |
| `desc` | `AiMarkDesc` | yes | What was generated. |

**Returns** `Result<number>`: Refused for an empty kind or label. The answer's data is `{ marked: true }`.

Binding symbol `og_platform_ai_mark` · publish builds: kept

```rust
/// Disclose AI-generated content the game shows.
#[og::returns("Refused for an empty kind or label. The answer's data is `{ marked: true }`.")]
pub fn aiMark(
    /// The world.
    world: World,
    /// What was generated.
    desc: AiMarkDesc,
) -> Result<u32> {
}
```

<sub>Module `platform` line 272</sub>
