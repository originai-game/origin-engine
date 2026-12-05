import { file } from '@origingame/engine/author';
export default file.theme({
  "about": "Cartoon: a light panel under a coloured header, a thick clean outline, a gloss band and a 3D lip, round corners, chunky display type, bouncy motion (Brawl Stars, Clash Royale).",
  "color": { "source": "#ff8a3d", "accent": "#2ec4a6", "neutral": "#8a7560", "variant": "vibrant", "tone": "light", "neutralChroma": 0.058 },
  "shape": "round",
  "type": "rounded-display",
  "motion": "bouncy",
  "effects": "sheen",
  "sound": "cute",
  "icons": "sticker",
  "density": "touch",
  "pack": {
    "variants": {
      "Surface.window": "rounded-panel bg-linear-to-b from-glass-hi to-glass-lo text-fg shadow-panel",
      "Surface.band": "bg-linear-to-b from-accent-hi to-accent-lo border-b-2 border-outline inset-shadow-lit",
      "Surface.face": "rounded-button bg-linear-to-b from-raised-hi to-raised-lo surface-lip text-fg shadow-raise",
      "Surface.slot": "rounded-card bg-tile text-fg shadow-edge border-thick @Surface.rim",
      "Type.title": "font-display text-title font-black tracking-xs leading-none text-stage-fg text-stroke-3 text-stroke-outline text-shadow-lift",
      "Type.label": "font-display font-black tracking-xs leading-none",
      "Type.kicker": "font-display text-xs font-black uppercase tracking-wide leading-none text-accent-ink",
      "Panel.subtitle": "@Type.kicker text-accent-fill-fg",
      "Ability.box": "size-ability", "Ability.box.ultimate": "size-ultimate"
    },
    "theme": {
      "shadow": {
        "panel": "0 0 0 3px #3a2416, 0 8px 0 3px #3a2416, 0 28px 44px -10px rgb(0 0 0 / 0.55)",
        "plate": "0 0 0 2px #3a2416, 0 4px 0 2px #3a2416",
        "raise": "inset 0 2px 0 0 rgb(255 255 255 / 0.4), 0 0 0 2px #3a2416, 0 5px 0 2px #3a2416",
        "raise-hover": "inset 0 2px 0 0 rgb(255 255 255 / 0.55), 0 0 0 2px #3a2416, 0 6px 0 2px #3a2416",
        "held": "inset 0 3px 0 0 rgb(0 0 0 / 0.3), 0 0 0 2px #3a2416",
        "key": "0 0 0 2px #3a2416, 0 3px 0 2px #3a2416",
        "edge": "0 0 0 2px #3a2416",
        "sunk": "inset 0 0 0 2px #3a2416, inset 0 4px 0 0 rgb(0 0 0 / 0.3)"
      },
      "size": {"ability":{"compact":48,"comfortable":72,"touch":72,"pad":72},"ultimate":{"compact":60,"comfortable":104,"touch":104,"pad":104}},
      "duration": {"ready-pulse": 950, "flash": 280, "damage": 950, "damage-stagger": 70, "trail-hold": 350, "trail": 650, "hit": 480, "arc": 750},
      "scale": {"ready-pulse": 1.09, "damage-pop": 1.65, "combo-pop": 1.38, "press": 0.88},
      "opacity": {"sweep": 0.58, "flash": 0.72},
      "stroke": {"arc": 15}
    }
  }
});
