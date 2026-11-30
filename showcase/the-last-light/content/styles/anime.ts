import { file } from '@origingame/engine/author';
export default file.theme({
  "about": "Anime RPG: dark translucent glass with a lit top edge, soft corners, a clean sans, standard motion (Honkai: Star Rail, Genshin Impact).",
  "color": { "source": "#e8c37a", "accent": "#7fd4ff", "neutral": "#3a4a6b", "variant": "tonal", "scheme": "dark" },
  "material": "glass",
  "shape": "soft",
  "type": "sans",
  "motion": "standard",
  "ornament": { "panel": "hairline" },
  "effects": "glow",
  "sound": "glass",
  "icons": "glow",
  "density": "comfortable",
  "pack": {
    "variants": {"Ability.box": "size-ability", "Ability.box.ultimate": "size-ultimate"},
    "theme": {
      "size": {"ability":{"compact":44,"comfortable":64,"touch":64,"pad":64},"ultimate":{"compact":60,"comfortable":104,"touch":104,"pad":104}},
      "duration": {"ready-pulse": 1600, "flash": 260, "damage": 1000, "damage-stagger": 60, "trail-hold": 300, "trail": 600, "hit": 450, "arc": 700},
      "scale": {"ready-pulse": 1.04, "damage-pop": 1.5, "combo-pop": 1.25, "press": 0.94},
      "opacity": {"sweep": 0.6, "flash": 0.8},
      "stroke": {"arc": 10}
    }
  }
});
