<!-- Generated from crates/og-api/api.ogt and checked input/component declarations by og api gen. -->

<a id="behavior-apiEvent"></a>
### `apiEvent`

The event an api method hands a callback that takes one, when no input caused it (the game's own call, or an agent's semantic action): type `action`, `key` the method's name, at no point.

`import { apiEvent } from "@origingame/engine/ui"` (behavior, `packages/engine/src/ui/behaviors/change.ts`).

```ts
apiEvent(world: World, key: string): UiEvent
```
