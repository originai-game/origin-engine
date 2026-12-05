import { file } from '@origingame/engine/author';
export default file.theme({
  "about": "Anime RPG: dark translucent glass with a lit top edge, soft corners, a clean sans, standard motion (Honkai: Star Rail, Genshin Impact).",
  "color": { "source": "#e8c37a", "accent": "#7fd4ff", "neutral": "#3a4a6b", "variant": "tonal", "tone": "dark", "neutralChroma": 0.068 },
  "shape": "soft",
  "type": "sans",
  "motion": "standard",
  "effects": "glow",
  "sound": "glass",
  "icons": "glow",
  "density": "comfortable",
  "pack": {
    "variants": {
      "Surface.window": "rounded-panel bg-glass backdrop-blur-regular text-fg shadow-panel",
      "Surface.band": "border-b border-border inset-shadow-lit",
      "Surface.strip": "bg-bg/40 border-b border-border",
      "Surface.plate": "rounded-card bg-layer-2/80 text-fg shadow-plate",
      "Surface.face": "rounded-capsule bg-linear-to-b from-raised-hi to-raised-lo text-fg shadow-raise",
      "Surface.key": "rounded-capsule bg-linear-to-b from-key-hi to-key-lo text-key-fg shadow-key font-display font-bold",
      "Surface.mark": "rotate-45 bg-accent",
      "Type.title": "font-display text-title font-semibold tracking-xs leading-none text-fg",
      "Type.label": "font-display font-semibold tracking-xs leading-none",
      "Type.kicker": "font-display text-xs font-semibold tracking-wide leading-none text-accent-ink",
      "Ability.box": "size-ability", "Ability.box.ultimate": "size-ultimate"
    },
    "theme": {
      "shadow": {
        "panel": "inset 0 1px 0 0 rgb(255 255 255 / 0.35), 0 24px 56px -16px rgb(0 0 0 / 0.7)",
        "plate": "inset 0 1px 0 0 rgb(255 255 255 / 0.18)",
        "raise": "inset 0 1px 0 0 rgb(255 255 255 / 0.3), 0 4px 12px -4px rgb(0 0 0 / 0.5)",
        "raise-hover": "inset 0 1px 0 0 rgb(255 255 255 / 0.45), 0 6px 16px -4px rgb(0 0 0 / 0.55)",
        "held": "inset 0 2px 4px 0 rgb(0 0 0 / 0.4)",
        "key": "inset 0 1px 0 0 rgb(255 255 255 / 0.3)",
        "sunk": "inset 0 1px 3px 0 rgb(0 0 0 / 0.5)",
        "edge": "0 0 0 1px rgb(255 255 255 / 0.12)"
      },
      "size": {"ability":{"compact":44,"comfortable":64,"touch":64,"pad":64},"ultimate":{"compact":60,"comfortable":104,"touch":104,"pad":104}},
      "duration": {"ready-pulse": 1600, "flash": 260, "damage": 1000, "damage-stagger": 60, "trail-hold": 300, "trail": 600, "hit": 450, "arc": 700},
      "scale": {"ready-pulse": 1.04, "damage-pop": 1.5, "combo-pop": 1.25, "press": 0.94},
      "opacity": {"sweep": 0.6, "flash": 0.8},
      "stroke": {"arc": 10}
    }
  }
});
