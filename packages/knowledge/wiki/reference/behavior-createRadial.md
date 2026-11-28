<!-- Generated from crates/og-api/api.ogt and checked input/component declarations by og api gen. -->

<a id="behavior-createRadial"></a>
### `createRadial`

Radial selection (a weapon wheel, an emote wheel, a quick-chat ring): `count` sectors round a centre, the first at `start` radians (0 up), clockwise. The stick's angle past `deadZone` (0.35) picks a sector; the pointer's angle from the wheel's centre does too; the arrows and the d-pad step round it; letting the stick go, `confirm` or a press picks.

`import { createRadial } from "@origingame/engine/ui"` (behavior, `packages/engine/src/ui/behaviors/manipulation.ts`).

```ts
createRadial(options: { count: () => number; highlighted: () => number | null; setHighlighted: (index: number | null, why: Why) => void; onPick: (index: number, why: Why) => void; start?: number | undefined; deadZone?: number | undefined; /** Let go of the stick picks the sector it last pointed at (true). */ pickOnRelease?: boolean | undefined; })
```
