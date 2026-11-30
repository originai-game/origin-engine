import { file, ref } from '@origingame/engine/author';
import { images } from './parts.ts';

// Cartoon: a thick warm-dark outline round everything, glossy coloured
// buttons with a lip (blue, yellow primary, red danger), a cream panel under
// an orange header plank, an orange button under a white halo for the
// current choice (a selected row on the yellow plate, where the row's
// coloured inks still read), chunky capitals (Brawl Stars, Castle Crashers,
// Rayman Legends). Light scheme: the cream is the ground, in the outline's ink.
// Its labels are white under the outline's stroke wherever they stand on a
// coloured part.
export default file.theme({
  "about": "Cartoon: a thick warm-dark outline, glossy coloured buttons with a lip, a cream panel under an orange header, an orange button under a white halo for the current choice, chunky capitals, bouncy motion (Brawl Stars, Castle Crashers, Rayman Legends).",
  "color": { "source": "#ff7a1a", "accent": "#2a6fe0", "neutral": "#8a7560", "variant": "vibrant", "scheme": "light" },
  "material": "flat", "shape": "round", "type": "cartoon", "motion": "bouncy", "ornament": "none", "effects": "sheen", "sound": "cute", "icons": "sticker", "density": "touch",
  "frame": "lipped", "selection": "sticker", "pattern": "sunburst", "heading": "drop", "layout": "centered",
  "params": {
    "panel-pad": "px-5 pt-3 pb-6", "panel-tight": "px-2.5 pt-1.5 pb-3", "panel-rim": "border-[8px] border-b-[12px] border-transparent", "small": "font-bold",
    "title": "self-center -mt-1 px-8 pt-2 pb-3 nine-header font-display text-2xl leading-none text-part-on text-stroke-3 text-stroke-part-fg text-shadow-pop",
    "button-ink": "text-part-on text-stroke-3 text-stroke-part-fg", "primary-ink": "text-part-fg text-stroke-0", "danger-ink": "", "ghost-hover": "hover:text-part-orange",
    "ghost-on": "selected:text-part-on selected:text-stroke-3 selected:text-stroke-part-fg aria-pressed:text-part-on aria-pressed:text-stroke-3 aria-pressed:text-stroke-part-fg",
    "prompt-art": "nine-button-primary", "row-art": "nine-tab-on", "row-on": "text-part-fg",
    "line": "font-bold text-part-on text-stroke-2 text-stroke-part-fg group-data-current/entry:text-part-fg group-data-current/entry:text-stroke-0",
    "entry": "text-part-on text-stroke-2 text-stroke-part-fg data-current:text-part-fg data-current:text-stroke-0 data-current:-rotate-1 disabled:grayscale",
    "entry-danger": "nine-button-danger text-part-on text-stroke-3 text-stroke-part-fg data-current:-rotate-1 disabled:grayscale"
  },
  "pack": {
    "images": { ...images, "celebrate-crest": { "src": ref('@styles/shared/fx/cartoon/reward-crest.svg'), "slice": 0 } },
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
      "Flourish.target": "scheme-light rounded-field bg-part-on text-part-fg",
      "Flourish.aura": "rounded-field bg-part-orange opacity-soft shadow-glow shadow-part-orange animate-pulse",
      "Flourish.edge": "rounded-field",
      "Flourish.pose.purchase": "animate-[beat_400ms]",
      "Celebrate.badge": "animate-[zoom_400ms]",
      "Celebrate.heading": "nine-header px-10 py-4 -rotate-3 animate-[zoom_360ms_280ms]",
      "Celebrate.title": "font-display text-display-3xl compact:text-display-xl font-bold uppercase leading-flat text-part-on text-stroke-3 text-stroke-part-fg text-shadow-pop animate-[fade-out_100ms_1300ms]",
      "Celebrate.value": "font-display text-display-4xl compact:text-display-3xl font-bold leading-flat text-part-fg text-shadow-none animate-[fade-out_100ms_1300ms]",
    },
    "theme": {
      "colors": {
        "stage-hi": "#2a62b8", "stage-lo": "#1a3f99", "stage-glow": "#ffc61a",
        "fg": { "light": "#22142e", "dark": "#fff6e3" }, "fg-muted": { "light": "#4f3d5c", "dark": "#e6d6bd" }, "fg-subtle": { "light": "#62506d", "dark": "#b8a88f" },
        "gold": { "light": "#744800", "dark": "#ffcf5a" }, "xp": { "light": "#682db0", "dark": "#de85ff" }, "accent-ink": { "light": "#184ea6", "dark": "#93acf3" }, "epic": "#682db0", "part-fg": "#22142e", "part-on": "#ffffff", "part-gold": "#ffc61a", "part-orange": "#ff7a1a",
        "accent": "#2fae45", "accent-fg": "#22142e", "track": "#3a2f52"
      },
      "textShadow": { "wordmark": "0 5px 0 #22142e", "pop": "0 2px 0 #22142e" }
    }
  }
});
