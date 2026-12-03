import { file, ref } from '@origingame/engine/author';
// Retro Pixel RPG: crisp nearest-neighbor `pixelated` + staircase `corner-pixel`
// rendering, hard pixel drop shadows, generous border-to-title clearance on
// `Plate.frame.tag` and `Card.header` (titles NEVER collide with borders!),
// themed pixel HintBar & InputGlyph, on warm sunlit parchment & carved oak.
export default file.theme({
  "about": "Retro pixel RPG: crisp pixelated staircase corners, carved wood & sunlit parchment, generous border clearance, stepped chiptune motion.",
  "color": { "source": "#257a2e", "accent": "#ffd23d", "neutral": "#6b3415", "variant": "fidelity", "tone": "light" },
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
        "bg": "#e6d2ad",
        "bg-subtle": "#dbc397",
        "surface": "#f4e6ca",
        "surface-raised": "#fcf4e3",
        "layer-1": "#f4e6ca",
        "layer-2": "#ebd9b7",
        "layer-3": "#e0ca9f",
        "layer-4": "#d4ba8a",
        "raised-hi": "#fcf4e3",
        "raised-lo": "#ead8b5",
        "raised-hover-hi": "#fff9ed",
        "raised-hover-lo": "#f2e4c7",
        "raised-pressed": "#dec79c",
        "tile": "#e8d5b0",
        "tile-pressed": "#d9c296",
        "border": "#9c6b3a",
        "border-strong": "#6b3b18",
        "fg": "#2a1206",
        "fg-muted": "#4e2e12",
        "fg-subtle": "#613d1c",
        "accent": "#104c20",
        "accent-fg": "#ffffff",
        "accent-hi": "#105926",
        "accent-lo": "#0c421b",
        "accent-fill-fg": "#ffffff",
        "success": "#105926",
        "success-fg": "#ffffff",
        "success-hi": "#105926",
        "success-lo": "#0c421b",
        "success-fill-fg": "#ffffff",
        "gold": "#6e4200",
        "gold-fg": "#ffffff",
        "gold-fill": "#f5be36",
        "gold-fill-fg": "#2a1206",
        "legendary-fill": "#f29c1f",
        "legendary-fill-fg": "#2a1206",
        "boss-hi": "#b51c2a",
        "boss-lo": "#8c121e",
        "boss-fill-fg": "#ffffff",
        "danger": "#9c1414",
        "danger-hi": "#b51c1d",
        "danger-lo": "#8f1212",
        "danger-fill-fg": "#ffffff",
        "warn": "#8c2c00",
        "key-hi": "#f7ebd2",
        "key-lo": "#e5d0a8",
        "key-fg": "#2a1206"
      }
    }
  }
});
