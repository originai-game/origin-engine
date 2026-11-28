<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`story`](../story.md) · [index](../index.md)

<a id="fn-barks"></a>

### `og.story.barks`

The barks being said, by entity: draw each over its entity (a speech bubble) until it ends.

```ts
og.story.barks(world: World): readonly BarkView[]
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world. |

**Returns** `readonly BarkView[]`.

Binding symbol `og_story_barks` · publish builds: kept

```rust
/// The barks being said, by entity: draw each over its entity (a speech bubble) until it ends.
pub fn barks(
    /// The world.
    world: World,
) -> List<BarkView> {
}
```

<sub>Module `story` line 576</sub>
