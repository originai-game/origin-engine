import { file } from '@origingame/engine/author';
export default file.theme({
  "about": "High fantasy: planed wood with a bevel, round corners, a classic serif, standard motion, runes on panels (CRPG inventories, tavern boards).",
  "color": { "source": "#c8902e", "accent": "#e3b65a", "neutral": "#7a5233", "variant": "tonal", "tone": "dark", "neutralChroma": 0.088 },
  "shape": "round",
  "type": "classic-serif",
  "motion": "standard",
  "effects": "dust",
  "sound": "wood",
  "icons": "sticker",
  "pack": {
    "variants": {
      "Surface.window": "corner-scoop rounded-panel bg-linear-to-b from-glass-hi to-glass-lo surface-wood text-fg shadow-panel border-thick border-gradient-[linear-gradient(180deg,var(--color-accent-edge-hi),var(--color-accent-active)_40%,var(--color-accent-edge-lo))]",
      "Surface.band": "bg-linear-to-b from-layer-4 to-layer-2 surface-wood border-b-2 border-accent-border inset-shadow-lit",
      "Surface.strip": "bg-bg/60 border-b border-accent-border/50",
      "Surface.plate": "rounded-card bg-linear-to-b from-plate-hi to-plate-lo surface-bevel text-fg shadow-plate inset-ring-hairline inset-ring-accent-border/60",
      "Surface.face": "rounded-button bg-linear-to-b from-raised-hi to-raised-lo surface-bevel text-fg shadow-raise",
      "Surface.key": "rounded-full bg-linear-to-b from-accent-hi to-accent-lo text-accent-fill-fg shadow-key font-display font-bold",
      "Surface.rule": "h-px bg-linear-to-r from-transparent via-accent-border to-transparent",
      "Type.title": "font-display text-title font-bold tracking-xs leading-none text-fg text-shadow-lift",
      "Type.label": "font-display font-bold tracking-xs leading-none",
      "Ability.box": "size-ability", "Ability.box.ultimate": "size-ultimate"
    },
    "theme": {
      "size": {"ability":{"compact":44,"comfortable":64,"touch":64,"pad":64},"ultimate":{"compact":56,"comfortable":96,"touch":96,"pad":96}},
      "duration": {"ready-pulse": 1700, "flash": 240, "damage": 950, "damage-stagger": 55, "trail-hold": 320, "trail": 580, "hit": 460, "arc": 720},
      "scale": {"ready-pulse": 1.05, "damage-pop": 1.48, "combo-pop": 1.24, "press": 0.94},
      "opacity": {"sweep": 0.68, "flash": 0.78},
      "stroke": {"arc": 12}
    }
  }
});
