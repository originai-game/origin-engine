import { file, ref } from '@origingame/engine/author';
// Cartoon: chunky comic aesthetic with bold ink outlines, punchy orange/blue/gold
// glossy lipped surfaces (`surface-lip`), crisp high-contrast inks, and bouncy
// motion (Brawl Stars, Castle Crashers, Rayman Legends), on warm sunlit comic
// cream.
export default file.theme({
  "about": "Cartoon: chunky comic ink outlines, punchy orange/blue/gold lipped buttons, crisp contrast and bouncy motion on warm comic cream.",
  "color": { "source": "#ff7a1a", "accent": "#2563eb", "neutral": "#8a7560", "variant": "vibrant", "tone": "light" },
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
        "bg": "#f2e7d2",
        "bg-subtle": "#e7d8bc",
        "surface": "#fbf5e8",
        "surface-raised": "#ffffff",
        "layer-1": "#fbf5e8",
        "layer-2": "#f2e8d5",
        "layer-3": "#e8dac0",
        "layer-4": "#dccaa8",
        "raised-hi": "#ffffff",
        "raised-lo": "#efe4ce",
        "raised-hover-hi": "#ffffff",
        "raised-hover-lo": "#f7eedd",
        "raised-pressed": "#e3d4b8",
        "tile": "#ede0c7",
        "tile-pressed": "#dfd0b2",
        "border": "#543f66",
        "border-strong": "#1e122b",
        "fg": "#1e122b",
        "fg-muted": "#483559",
        "fg-subtle": "#5d496e",
        "accent": "#a83c00",
        "accent-fg": "#ffffff",
        "accent-hi": "#ff881a",
        "accent-lo": "#eb6600",
        "accent-fill-fg": "#1e122b",
        "accent-ink": "#184ea6",
        "gold": "#6c4100",
        "gold-fg": "#ffffff",
        "gold-fill": "#ffc72c",
        "gold-fill-fg": "#1e122b",
        "legendary-fill": "#ffa812",
        "legendary-fill-fg": "#1e122b",
        "boss-hi": "#e11d38",
        "boss-lo": "#a8132a",
        "boss-fill-fg": "#ffffff"
      }
    }
  }
});
