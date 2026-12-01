import { file, ref } from '@origingame/engine/author';
// Cartoon: chunky comic aesthetic with bold ink outlines, punchy orange/blue/gold
// glossy lipped surfaces (`surface-lip`), crisp high-contrast inks, and bouncy
// motion (Brawl Stars, Castle Crashers, Rayman Legends). Supports BOTH warm
// sunlit comic cream light mode AND rich midnight-plum comic dark mode!
export default file.theme({
  "about": "Cartoon: chunky comic ink outlines, punchy orange/blue/gold lipped buttons, crisp contrast and bouncy motion in both light and dark modes.",
  "color": { "source": "#ff7a1a", "accent": "#2563eb", "neutral": "#8a7560", "variant": "vibrant", "scheme": "light" },
  "material": "flat", "shape": "round", "type": "cartoon", "motion": "bouncy", "ornament": "none", "effects": "sheen", "sound": "cute", "icons": "sticker", "density": "touch",
  "frame": "lipped", "selection": "sticker", "pattern": "sunburst", "heading": "drop", "layout": "centered",
  "pack": {
    "images": { "celebrate-crest": { "src": ref('@styles/shared/fx/cartoon/reward-crest.svg'), "slice": 0 } },
    "materials": { "celebrate-light": ref('@styles/shared/fx/cartoon/reward.ui-material.ts') },
    "emitters": {
      "flourish-rays": ref('@styles/shared/fx/cartoon/flourish/rays.particles.ts'),
      "flourish-charge": ref('@styles/shared/fx/cartoon/flourish/charge.particles.ts'),
      "flourish-light-column": ref('@styles/shared/fx/cartoon/flourish/light-column.particles.ts'),
      "flourish-shards": ref('@styles/shared/fx/cartoon/flourish/shards.particles.ts'),
      "flourish-coin-glints": ref('@styles/shared/fx/cartoon/flourish/coin-glints.particles.ts'),
      "flourish-wash": ref('@styles/shared/fx/cartoon/flourish/wash.particles.ts'),
      "flourish-flash": ref('@styles/shared/fx/cartoon/flourish/flash.particles.ts'),
      "flourish-twinkle": ref('@styles/shared/fx/cartoon/flourish/twinkle.particles.ts'),
      "flourish-glints": ref('@styles/shared/fx/cartoon/flourish/glints.particles.ts'),
      "flourish-shock-ring": ref('@styles/shared/fx/cartoon/flourish/shock-ring.particles.ts'),
      "flourish-charge-glow": ref('@styles/shared/fx/cartoon/flourish/charge-glow.particles.ts'),
      "flourish-coins": ref('@styles/shared/fx/cartoon/flourish/coins.particles.ts'),
      "flourish-rise": ref('@styles/shared/fx/cartoon/flourish/rise.particles.ts'),
      "flourish-motes": ref('@styles/shared/fx/cartoon/flourish/motes.particles.ts'),
      "confetti": ref('@styles/shared/fx/cartoon/confetti.particles.ts'), "embers": ref('@styles/shared/fx/cartoon/embers.particles.ts'),
      "sparks": ref('@styles/shared/fx/cartoon/sparks.particles.ts'), "firework": ref('@styles/shared/fx/cartoon/firework.particles.ts')
    },
    "variants": {
      "Flourish.target": "corner-squircle rounded-field bg-surface-raised text-fg border-regular border-border-strong",
      "Flourish.aura": "corner-squircle rounded-field bg-accent opacity-soft shadow-glow shadow-accent animate-pulse",
      "Flourish.edge": "corner-squircle rounded-field",
      "Flourish.pose.purchase": "animate-[beat_400ms]",
      "Celebrate.badge": "animate-[zoom_400ms]",
      "Celebrate.heading": "corner-squircle rounded-card bg-accent-hi px-8 py-3 border-thick border-border-strong -rotate-2 animate-[zoom_360ms_280ms]",
      "Celebrate.title": "font-display text-display-3xl phone:text-display-xl font-black uppercase leading-flat text-accent-fill-fg text-shadow-soft animate-[fade-out_100ms_1300ms]",
      "Celebrate.value": "font-display text-display-4xl phone:text-display-3xl font-black leading-flat text-fg animate-[fade-out_100ms_1300ms]"
    },
    "theme": {
      "colors": {
        "bg": { "light": "#f2e7d2", "dark": "#0c1428" },
        "bg-subtle": { "light": "#e7d8bc", "dark": "#111d38" },
        "surface": { "light": "#fbf5e8", "dark": "#172547" },
        "surface-raised": { "light": "#ffffff", "dark": "#203361" },
        "layer-1": { "light": "#fbf5e8", "dark": "#172547" },
        "layer-2": { "light": "#f2e8d5", "dark": "#1c2c54" },
        "layer-3": { "light": "#e8dac0", "dark": "#233666" },
        "layer-4": { "light": "#dccaa8", "dark": "#2b427a" },
        "raised-hi": { "light": "#ffffff", "dark": "#2d4682" },
        "raised-lo": { "light": "#efe4ce", "dark": "#223566" },
        "raised-hover-hi": { "light": "#ffffff", "dark": "#365499" },
        "raised-hover-lo": { "light": "#f7eedd", "dark": "#283f78" },
        "raised-pressed": { "light": "#e3d4b8", "dark": "#19284d" },
        "tile": { "light": "#ede0c7", "dark": "#142140" },
        "tile-pressed": { "light": "#dfd0b2", "dark": "#0e1830" },
        "border": { "light": "#543f66", "dark": "#38528a" },
        "border-strong": { "light": "#1e122b", "dark": "#070b17" },
        "fg": { "light": "#1e122b", "dark": "#fff8eb" },
        "fg-muted": { "light": "#483559", "dark": "#cbd7f0" },
        "fg-subtle": { "light": "#5d496e", "dark": "#9eb2d9" },
        "accent": { "light": "#a83c00", "dark": "#ffa34d" },
        "accent-fg": { "light": "#ffffff", "dark": "#1a0e26" },
        "accent-hi": { "light": "#b53d00", "dark": "#ffb024" },
        "accent-lo": { "light": "#8f2e00", "dark": "#f08e0c" },
        "accent-fill-fg": { "light": "#ffffff", "dark": "#1a0e26" },
        "accent-ink": { "light": "#184ea6", "dark": "#7db2ff" },
        "gold": { "light": "#7a4c00", "dark": "#ffd24c" },
        "gold-fg": { "light": "#ffffff", "dark": "#211400" }
      }
    }
  }
});
