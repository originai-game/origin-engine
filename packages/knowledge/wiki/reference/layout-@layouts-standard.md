<!-- Generated from the built-in catalogue owners by og api gen. -->

<a id="layout-@layouts-standard"></a>
### `@layouts/standard`

Built-in declarative spatial layout (file.layout): responsive HUD slots and screen topology, not a typed TSX composition. Select the built-in directly with project.ts ui.layout, or copy its editable source and wire a project-owned reference with og add layout. --into is only for TSX compositions.

```json
{
  "builtin": {
    "ui": {
      "layout": "@layouts/standard"
    }
  },
  "destination": "content/layouts/standard.ts",
  "kind": "spatial",
  "source": "templates/layouts/standard.layout.ts",
  "usage": "og add layout @layouts/standard",
  "wired": "project.ts ui.layout = ref('base/layouts/standard')"
}
```

```ts
import { file } from '@origingame/engine/author';

// Standard spatial topology: leading-rail menus on desktop collapsing to a
// bottom stack on portrait phones, and a four-corner + bottom-center HUD
// band capped to 16:9 on ultrawides.
export default file.layout({
  about: 'Standard leading-rail menus and four-corner + bottom-center HUD.',
  density: 'auto',
  hud: {
    maxAspect: 16 / 9,
    margin: 16,
    gap: 12,
    touchClearance: 'stack',
    slots: {
      objectives: { zone: 'top-start', order: 0, align: 'start', direction: 'column' },
      status: { zone: 'top-start', order: 1, align: 'start', direction: 'column' },
      banner: { zone: 'top-center', order: 0, align: 'center', direction: 'column' },
      minimap: { zone: 'top-end', order: 0, align: 'end', direction: 'column' },
      feed: { zone: 'top-end', order: 1, align: 'end', direction: 'column' },
      prompt: { zone: 'center', order: 0, align: 'center', direction: 'column' },
      vitals: {
        zone: 'bottom-start',
        order: 0,
        align: 'start',
        direction: 'column',
        overrides: {
          phonePortrait: { compact: true },
          phoneLandscape: { compact: true },
        },
      },
      abilities: {
        zone: 'bottom-center',
        order: 0,
        align: 'center',
        direction: 'row',
        overrides: {
          phonePortrait: { compact: true },
          phoneLandscape: { compact: true },
        },
      },
      ammo: {
        zone: 'bottom-end',
        order: 0,
        align: 'end',
        direction: 'column',
        overrides: {
          phonePortrait: { compact: true },
          phoneLandscape: { compact: true },
        },
      },
      touch: { zone: 'bottom-center', order: 100, align: 'stretch', direction: 'row' },
    },
  },
  screens: {
    'main-menu': {
      arrangement: 'rail-start',
      measure: 'md',
      padding: 32,
      gap: 16,
      showAside: true,
      showFooter: true,
      overrides: {
        phonePortrait: { arrangement: 'bottom-stack', measure: 'full', padding: 20, showAside: false },
        phoneLandscape: { arrangement: 'rail-start', measure: 'sm', padding: 16, showAside: false },
      },
    },
    pause: {
      arrangement: 'rail-start',
      measure: 'sm',
      padding: 32,
      gap: 16,
      showAside: false,
      showFooter: true,
      overrides: {
        phonePortrait: { arrangement: 'bottom-stack', measure: 'full', padding: 20 },
        phoneLandscape: { padding: 16 },
      },
    },
    settings: {
      arrangement: 'split',
      measure: 'lg',
      padding: 28,
      gap: 16,
      showAside: true,
      showFooter: true,
      overrides: {
        phonePortrait: { arrangement: 'sheet', measure: 'full', padding: 16, showAside: false },
      },
    },
  },
});
```
