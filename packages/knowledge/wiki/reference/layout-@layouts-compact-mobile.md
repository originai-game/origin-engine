<!-- Generated from the built-in catalogue owners by og api gen. -->

<a id="layout-@layouts-compact-mobile"></a>
### `@layouts/compact-mobile`

Built-in declarative spatial layout (file.layout): responsive HUD slots and screen topology, not a typed TSX composition. Select the built-in directly with project.ts ui.layout, or copy its editable source and wire a project-owned reference with og add layout. --into is only for TSX compositions.

```json
{
  "builtin": {
    "ui": {
      "layout": "@layouts/compact-mobile"
    }
  },
  "destination": "content/layouts/compact-mobile.ts",
  "kind": "spatial",
  "source": "templates/layouts/compact-mobile.layout.ts",
  "usage": "og add layout @layouts/compact-mobile",
  "wired": "project.ts ui.layout = ref('base/layouts/compact-mobile')"
}
```

```ts
import { file } from '@origingame/engine/author';

// Touch-first compact topology: 44pt targets, bottom sheets on narrow screens,
// inset touch clearance, and compact peripheral HUD slots.
export default file.layout({
  about: 'Touch-first topology with 44pt density, bottom sheets, and compact peripheral HUD.',
  density: 'touch',
  hud: {
    maxAspect: 16 / 9,
    margin: 12,
    gap: 8,
    touchClearance: 'inset',
    slots: {
      vitals: { zone: 'top-start', order: 0, align: 'start', direction: 'column', compact: true },
      objectives: { zone: 'top-start', order: 1, align: 'start', direction: 'column', compact: true },
      banner: { zone: 'top-center', order: 0, align: 'center', direction: 'column', compact: true },
      minimap: { zone: 'top-end', order: 0, align: 'end', direction: 'column', compact: true },
      feed: { zone: 'top-end', order: 1, align: 'end', direction: 'column', compact: true },
      abilities: { zone: 'bottom-center', order: 0, align: 'center', direction: 'row', compact: true },
      ammo: { zone: 'bottom-end', order: 0, align: 'end', direction: 'column', compact: true },
      prompt: { zone: 'center', order: 0, align: 'center', direction: 'column' },
      touch: { zone: 'bottom-center', order: 100, align: 'stretch', direction: 'row' },
    },
  },
  screens: {
    'main-menu': {
      arrangement: 'bottom-stack',
      measure: 'md',
      padding: 20,
      gap: 14,
      showAside: false,
      showFooter: true,
      overrides: {
        phonePortrait: { measure: 'full', padding: 16 },
        phoneLandscape: { arrangement: 'rail-start', measure: 'sm', padding: 14 },
      },
    },
    pause: {
      arrangement: 'sheet',
      measure: 'md',
      padding: 20,
      gap: 14,
      showAside: false,
      showFooter: true,
      overrides: {
        phonePortrait: { measure: 'full', padding: 16 },
      },
    },
    settings: {
      arrangement: 'sheet',
      measure: 'lg',
      padding: 20,
      gap: 14,
      showAside: false,
      showFooter: true,
      overrides: {
        phonePortrait: { measure: 'full', padding: 14 },
      },
    },
  },
});
```
