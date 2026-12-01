import { file, ref } from '@origingame/engine/author';
// Candy: glossy toy plastic. Juicy squircle pills with crisp 3D lip (`surface-lip`)
// and specular rim (`surface-rim`), berry-pink primary, sunny gold highlights,
// bouncy spring motion (Fall Guys, Astro's Playroom). Supports BOTH sunlit
// sugar-lavender light mode AND deep berry-plum toy plastic dark mode!
export default file.theme({
  "about": "Candy: glossy squircle toy plastic with 3D lip and top catchlight, berry-pink primary, sunny gold accents, bouncy motion — crisp in both light and dark modes.",
  "color": { "source": "#e0185f", "accent": "#ffd23a", "neutral": "#5b3fb0", "variant": "vibrant", "scheme": "light" },
  "material": "plastic", "shape": "round", "type": "bubble", "motion": "bouncy", "ornament": "none", "effects": "sheen", "sound": "cute", "icons": "sticker", "density": "touch",
  "frame": "lipped", "selection": "sticker", "pattern": "stripes", "heading": "drop", "layout": "centered",
  "pack": {
    "images": { "celebrate-crest": { "src": ref('@styles/shared/fx/candy/reward-crest.svg'), "slice": 0 } },
    "materials": { "celebrate-light": ref('@styles/shared/fx/candy/reward.ui-material.ts') },
    "emitters": {
      "flourish-rays": ref('@styles/shared/fx/candy/flourish/rays.particles.ts'),
      "flourish-charge": ref('@styles/shared/fx/candy/flourish/charge.particles.ts'),
      "flourish-light-column": ref('@styles/shared/fx/candy/flourish/light-column.particles.ts'),
      "flourish-shards": ref('@styles/shared/fx/candy/flourish/shards.particles.ts'),
      "flourish-coin-glints": ref('@styles/shared/fx/candy/flourish/coin-glints.particles.ts'),
      "flourish-wash": ref('@styles/shared/fx/candy/flourish/wash.particles.ts'),
      "flourish-flash": ref('@styles/shared/fx/candy/flourish/flash.particles.ts'),
      "flourish-twinkle": ref('@styles/shared/fx/candy/flourish/twinkle.particles.ts'),
      "flourish-glints": ref('@styles/shared/fx/candy/flourish/glints.particles.ts'),
      "flourish-shock-ring": ref('@styles/shared/fx/candy/flourish/shock-ring.particles.ts'),
      "flourish-charge-glow": ref('@styles/shared/fx/candy/flourish/charge-glow.particles.ts'),
      "flourish-coins": ref('@styles/shared/fx/candy/flourish/coins.particles.ts'),
      "flourish-rise": ref('@styles/shared/fx/candy/flourish/rise.particles.ts'),
      "flourish-motes": ref('@styles/shared/fx/candy/flourish/motes.particles.ts'),
      "confetti": ref('@styles/shared/fx/candy/confetti.particles.ts'), "embers": ref('@styles/shared/fx/candy/embers.particles.ts'),
      "sparks": ref('@styles/shared/fx/candy/sparks.particles.ts'), "firework": ref('@styles/shared/fx/candy/firework.particles.ts')
    },
    "variants": {
      "Flourish.target": "corner-squircle rounded-capsule bg-surface-raised text-fg",
      "Flourish.aura": "corner-squircle rounded-capsule bg-accent opacity-soft shadow-glow-lg shadow-accent animate-pulse",
      "Flourish.edge": "corner-squircle rounded-capsule",
      "Flourish.pose.purchase": "animate-[beat_440ms]",
      "Celebrate.badge": "animate-[zoom_440ms]",
      "Celebrate.heading": "animate-[zoom_400ms_280ms]",
      "Celebrate.title": "font-display text-display-3xl phone:text-display-xl font-black uppercase leading-flat text-fg text-shadow-soft animate-[fade-out_100ms_1300ms]",
      "Celebrate.value": "font-display text-display-4xl phone:text-display-3xl font-black leading-flat text-accent text-shadow-soft animate-[fade-out_100ms_1300ms]"
    },
    "theme": {
      "size": { "ultimate": { "compact": 64, "comfortable": 108, "touch": 108, "pad": 108 } },
      "colors": {
        "bg": { "light": "#efeafd", "dark": "#160c2b" },
        "bg-subtle": { "light": "#e3dbfa", "dark": "#1e113b" },
        "surface": { "light": "#faf8ff", "dark": "#28164d" },
        "surface-raised": { "light": "#ffffff", "dark": "#361e66" },
        "layer-1": { "light": "#faf8ff", "dark": "#28164d" },
        "layer-2": { "light": "#f0ebff", "dark": "#301b5c" },
        "layer-3": { "light": "#e4dcfa", "dark": "#3b226e" },
        "layer-4": { "light": "#d6cbf5", "dark": "#472b82" },
        "raised-hi": { "light": "#ffffff", "dark": "#45297d" },
        "raised-lo": { "light": "#ece5ff", "dark": "#341e61" },
        "raised-hover-hi": { "light": "#ffffff", "dark": "#523291" },
        "raised-hover-lo": { "light": "#f4efff", "dark": "#3f2573" },
        "raised-pressed": { "light": "#dcd1fa", "dark": "#28164d" },
        "tile": { "light": "#ebe3fc", "dark": "#221242" },
        "tile-pressed": { "light": "#dcd0f7", "dark": "#190d33" },
        "fg": { "light": "#241852", "dark": "#fdf7ff" },
        "fg-muted": { "light": "#473b7d", "dark": "#dccff7" },
        "fg-subtle": { "light": "#5a4f8c", "dark": "#b5a6db" },
        "accent": { "light": "#b50c5e", "dark": "#ff7ac4" },
        "accent-fg": { "light": "#ffffff", "dark": "#1c0212" },
        "accent-hi": { "light": "#d61578", "dark": "#ff5eb8" },
        "accent-lo": { "light": "#ab0a5e", "dark": "#db258c" },
        "accent-fill-fg": { "light": "#ffffff", "dark": "#1c0212" },
        "accent-ink": { "light": "#a80b58", "dark": "#ff96d0" },
        "danger-hi": { "light": "#d92b24", "dark": "#e5322e" },
        "danger-lo": { "light": "#ad1c17", "dark": "#b81915" },
        "danger-fill-fg": { "light": "#ffffff", "dark": "#ffffff" },
        "gold": { "light": "#855200", "dark": "#ffd84d" },
        "gold-fg": { "light": "#ffffff", "dark": "#211400" },
        "focus": { "light": "#9c1068", "dark": "#ffd84d" }
      },
      "duration": { "ready-pulse": 900, "flash": 320, "damage": 1000, "damage-stagger": 80, "trail-hold": 400, "trail": 700, "hit": 500, "arc": 800 },
      "scale": { "ready-pulse": 1.1, "damage-pop": 1.7, "combo-pop": 1.4, "press": 0.88 },
      "opacity": { "sweep": 0.55, "flash": 0.6 },
      "stroke": { "arc": 16 }
    }
  }
});
