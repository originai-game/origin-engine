import { file } from '@origingame/engine/author';

// Bottom-docked tray layout: vitals, abilities and resources dock along the
// bottom edge while top corners stay light for minimap and status.
export default file.layout({
  about: 'Bottom-docked primary tray HUD with split utility screens.',
  density: 'compact',
  hud: {
    maxAspect: 2.0,
    margin: 12,
    gap: 10,
    touchClearance: 'stack',
    slots: {
      objectives: { zone: 'top-start', order: 0, align: 'start', direction: 'column' },
      banner: { zone: 'top-center', order: 0, align: 'center', direction: 'column' },
      feed: { zone: 'top-end', order: 0, align: 'end', direction: 'column' },
      minimap: { zone: 'bottom-start', order: 0, align: 'start', direction: 'column' },
      vitals: { zone: 'bottom-center', order: 0, align: 'center', direction: 'row' },
      abilities: { zone: 'bottom-center', order: 1, align: 'center', direction: 'row' },
      ammo: { zone: 'bottom-end', order: 0, align: 'end', direction: 'column' },
      status: { zone: 'bottom-end', order: 1, align: 'end', direction: 'column' },
      prompt: { zone: 'center', order: 0, align: 'center', direction: 'column' },
      touch: { zone: 'bottom-center', order: 100, align: 'stretch', direction: 'row' },
    },
  },
  screens: {
    'main-menu': {
      arrangement: 'bottom-stack',
      measure: 'md',
      padding: 28,
      gap: 16,
      showAside: false,
      showFooter: true,
      overrides: {
        phonePortrait: { measure: 'full', padding: 16 },
      },
    },
    settings: {
      arrangement: 'split',
      measure: 'xl',
      padding: 24,
      gap: 16,
      showAside: true,
      showFooter: true,
      overrides: {
        phonePortrait: { arrangement: 'sheet', measure: 'full', padding: 14, showAside: false },
      },
    },
  },
});
