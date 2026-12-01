import { file, ref } from '@origingame/engine/author';
// Retro Pixel RPG: crisp nearest-neighbor `pixelated` + staircase `corner-pixel`
// rendering, hard pixel drop shadows, generous border-to-title clearance on
// `Plate.frame.tag` and `Card.header` (titles NEVER collide with borders!),
// themed pixel HintBar & InputGlyph, and full dual-scheme support: warm sunlit
// parchment & carved oak in light mode + dark-dungeon indigo & torchlight in dark mode!
export default file.theme({
  "about": "Retro pixel RPG: crisp pixelated staircase corners, carved wood & parchment light mode, dark-dungeon indigo dark mode, generous border clearance, stepped chiptune motion.",
  "color": { "source": "#257a2e", "accent": "#ffd23d", "neutral": "#6b3415", "variant": "fidelity", "scheme": "light" },
  "material": "pixel", "shape": "pixel", "type": "pixel", "motion": "stepped", "effects": "pixel-burst", "sound": "chiptune", "icons": "pixel",
  "frame": "flat", "selection": "cursor", "pattern": "scanlines", "heading": "outline", "layout": "compact",
  "pack": {
    "images": {
      "celebrate-crest": { "src": ref('@styles/shared/fx/pixel/reward-crest.svg'), "slice": 0 },
      "flourish-rays": { "src": ref('@styles/shared/fx/pixel/flourish-rays.svg'), "slice": 0 },
      "flourish-ring": { "src": ref('@styles/shared/fx/pixel/flourish-ring.svg'), "slice": 0 }
    },
    "materials": { "celebrate-light": ref('@styles/shared/fx/pixel/reward.ui-material.ts') },
    "emitters": {
      "flourish-rays": ref('@styles/shared/fx/pixel/flourish/rays.particles.ts'),
      "flourish-charge": ref('@styles/shared/fx/pixel/flourish/charge.particles.ts'),
      "flourish-light-column": ref('@styles/shared/fx/pixel/flourish/light-column.particles.ts'),
      "flourish-shards": ref('@styles/shared/fx/pixel/flourish/shards.particles.ts'),
      "flourish-coin-glints": ref('@styles/shared/fx/pixel/flourish/coin-glints.particles.ts'),
      "flourish-wash": ref('@styles/shared/fx/pixel/flourish/wash.particles.ts'),
      "flourish-flash": ref('@styles/shared/fx/pixel/flourish/flash.particles.ts'),
      "flourish-twinkle": ref('@styles/shared/fx/pixel/flourish/twinkle.particles.ts'),
      "flourish-glints": ref('@styles/shared/fx/pixel/flourish/glints.particles.ts'),
      "flourish-shock-ring": ref('@styles/shared/fx/pixel/flourish/shock-ring.particles.ts'),
      "flourish-charge-glow": ref('@styles/shared/fx/pixel/flourish/charge-glow.particles.ts'),
      "flourish-coins": ref('@styles/shared/fx/pixel/flourish/coins.particles.ts'),
      "flourish-rise": ref('@styles/shared/fx/pixel/flourish/rise.particles.ts'),
      "flourish-motes": ref('@styles/shared/fx/pixel/flourish/motes.particles.ts'),
      "confetti": ref('@styles/shared/fx/pixel/confetti.particles.ts'), "embers": ref('@styles/shared/fx/pixel/embers.particles.ts'),
      "sparks": ref('@styles/shared/fx/pixel/sparks.particles.ts'), "firework": ref('@styles/shared/fx/pixel/firework.particles.ts')
    },
    "variants": {
      "Flourish.target": "corner-pixel pixelated rounded-card bg-surface text-fg border-regular border-border-strong",
      "Flourish.aura": "corner-pixel pixelated rounded-card bg-gold opacity-soft animate-pulse",
      "Flourish.edge": "corner-pixel pixelated rounded-card",
      "Flourish.pose.purchase": "animate-[beat_280ms]",
      "Celebrate.badge": "animate-[zoom_320ms]",
      "Celebrate.heading": "corner-pixel pixelated rounded-card bg-surface border-thick border-border-strong px-8 py-3 animate-[zoom_240ms_280ms]",
      "Celebrate.title": "font-display text-display-3xl phone:text-display-xl font-bold uppercase leading-flat text-gold text-shadow-lift animate-[fade-out_100ms_1300ms]",
      "Celebrate.value": "font-display text-display-4xl phone:text-display-3xl font-bold leading-flat text-gold -translate-y-2 animate-[fade-out_100ms_1300ms]"
    },
    "theme": {
      "colors": {
        "bg": { "light": "#e6d2ad", "dark": "#110e1c" },
        "bg-subtle": { "light": "#dbc397", "dark": "#181329" },
        "surface": { "light": "#f4e6ca", "dark": "#1f1936" },
        "surface-raised": { "light": "#fcf4e3", "dark": "#2a2247" },
        "layer-1": { "light": "#f4e6ca", "dark": "#1f1936" },
        "layer-2": { "light": "#ebd9b7", "dark": "#261f40" },
        "layer-3": { "light": "#e0ca9f", "dark": "#302750" },
        "layer-4": { "light": "#d4ba8a", "dark": "#3b3161" },
        "raised-hi": { "light": "#fcf4e3", "dark": "#382e5c" },
        "raised-lo": { "light": "#ead8b5", "dark": "#2b234a" },
        "raised-hover-hi": { "light": "#fff9ed", "dark": "#453a70" },
        "raised-hover-lo": { "light": "#f2e4c7", "dark": "#352c59" },
        "raised-pressed": { "light": "#dec79c", "dark": "#1f1936" },
        "tile": { "light": "#e8d5b0", "dark": "#1a142e" },
        "tile-pressed": { "light": "#d9c296", "dark": "#120e21" },
        "border": { "light": "#9c6b3a", "dark": "#4d4173" },
        "border-strong": { "light": "#6b3b18", "dark": "#7565a3" },
        "fg": { "light": "#2a1206", "dark": "#ffefc7" },
        "fg-muted": { "light": "#4e2e12", "dark": "#e0c596" },
        "fg-subtle": { "light": "#613d1c", "dark": "#b89b6e" },
        "accent": { "light": "#165c20", "dark": "#ffd04d" },
        "accent-fg": { "light": "#ffffff", "dark": "#1c1104" },
        "accent-hi": { "light": "#1d6b26", "dark": "#f2b72e" },
        "accent-lo": { "light": "#14521c", "dark": "#d49312" },
        "accent-fill-fg": { "light": "#ffffff", "dark": "#1c1104" },
        "gold": { "light": "#6e4200", "dark": "#ffd452" },
        "gold-fg": { "light": "#ffffff", "dark": "#1c1104" },
        "danger": { "light": "#9c1414", "dark": "#ff7a82" },
        "warn": { "light": "#8c2c00", "dark": "#ffad42" },
        "key-hi": { "light": "#f7ebd2", "dark": "#382e59" },
        "key-lo": { "light": "#e5d0a8", "dark": "#282042" },
        "key-fg": { "light": "#2a1206", "dark": "#ffefc7" }
      }
    }
  }
});
