import { file } from '@origingame/engine/author';
import { images } from './parts.ts';

// Candy: toy plastic. Fat white pills with a deep lavender lip and a soft
// shadow, a pink primary, a yellow pill under a white rim for the current
// choice, fat rounded lettering (Fall Guys, Astro's Playroom). Light scheme:
// the white plastic is the ground, in deep navy.
export default file.theme({
  "about": "Candy: glossy toy plastic pills with a deep lip and a soft shadow, a pink primary, a yellow pill under a white rim for the current choice, fat rounded lettering, bouncy motion (Fall Guys, Astro's Playroom).",
  "color": { "source": "#e0185f", "accent": "#ffd23a", "neutral": "#5b3fb0", "variant": "vibrant", "scheme": "light" },
  "material": "plastic", "shape": "round", "type": "bubble", "motion": "bouncy", "ornament": "none", "effects": "sheen", "sound": "cute", "icons": "sticker", "density": "touch",
  "frame": "lipped", "selection": "sticker", "pattern": "stripes", "heading": "drop",
  "params": {
    "heading-ink": "text-part-on", "heading-stroke": "text-stroke-part-pink", "wordmark-stroke": "4",
    "primary-ink": "text-part-on text-stroke-2 text-stroke-part-fg active:text-part-night active:text-stroke-part-on", "danger-ink": "text-part-on text-stroke-2 text-stroke-part-fg active:text-part-night active:text-stroke-part-on",
    "tab-on": "selected:text-part-on selected:text-stroke-2 selected:text-stroke-part-fg", "outline": "nine-button", "bar": "h-5 px-1 pt-1 pb-1.5", "row": "nine-entry", "ultimate": "size-27 compact:size-16"
  },
  "pack": {
    "images": images,
    "theme": {
      "colors": {
        "stage-hi": "#7b5cf0", "stage-lo": "#3a1f8c", "stage-glow": "#ff9ad5",
        "fg": { "light": "#2a1f5c", "dark": "#ffffff" }, "fg-muted": { "light": "#4e4486", "dark": "#d9d6f2" }, "fg-subtle": { "light": "#5d5691", "dark": "#a8a3d0" },
        "part-fg": "#2a1f5c", "part-on": "#ffffff", "part-gold": "#ffd23a", "part-pink": "#c80f50", "part-night": "#100b26",
        "accent": "#c80f50", "accent-fg": "#ffffff", "track": "#b4bae6"
      },
      "textShadow": { "wordmark": "0 4px 0 #98093c, 0 7px 0 #2a1f5c", "pop": "0 3px 0 #2a1f5c" },
      "duration": { "ready-pulse": 900, "flash": 320, "damage": 1000, "damage-stagger": 80, "trail-hold": 400, "trail": 700, "hit": 500, "arc": 800 },
      "scale": { "ready-pulse": 1.1, "damage-pop": 1.7, "combo-pop": 1.4, "press": 0.86 }, "opacity": { "sweep": 0.55, "flash": 0.6 }, "stroke": { "arc": 16 }
    }
  }
});
