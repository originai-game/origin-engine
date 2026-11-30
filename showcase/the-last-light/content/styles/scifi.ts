import { file } from '@origingame/engine/author';
export default file.theme({
  "about": "Scifi: dark glass, four cut corners, a technical condensed face, snappy motion, cyan accent bars (Zenless Zone Zero, Destiny 2).",
  "color": { "source": "#3fd6ff", "accent": "#3fd6ff", "neutral": "#1f3448", "variant": "vibrant", "scheme": "dark" },
  "material": "glass",
  "shape": "cut4",
  "type": "condensed-tech",
  "motion": "snappy",
  "ornament": { "button": "bar", "panel": "tab", "slot": "notch" },
  "effects": "spark",
  "sound": "arcade",
  "icons": "glow",
  "pack": {
    "variants": {"Ability.box": "size-ability", "Ability.box.ultimate": "size-ultimate"},
    "theme": {
      "size": {"ability":{"compact":44,"comfortable":64,"touch":64,"pad":64},"ultimate":{"compact":56,"comfortable":96,"touch":96,"pad":96}},
      "duration": {"ready-pulse": 1200, "flash": 180, "damage": 800, "damage-stagger": 40, "trail-hold": 200, "trail": 400, "hit": 400, "arc": 600},
      "scale": {"ready-pulse": 1.03, "damage-pop": 1.4, "combo-pop": 1.2, "press": 0.94},
      "opacity": {"sweep": 0.7, "flash": 0.9},
      "stroke": {"arc": 8}
    }
  }
});
