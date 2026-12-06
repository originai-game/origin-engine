// The effects every generated pack holds: each element in each form. A form
// says what happens and when (the prompt's action, the effect's length, its
// impact, what the engine adds round the drawing); an element says what it is
// made of. Neither knows a style: scripts/vfx-gen/styles.ts lists those.

export interface Element {
  id: string;
  /** The catalogue's element tag (vfx-pack.ts manifest). */
  tag: string;
  /** What it is made of and its colours, as a prompt says it. */
  matter: string;
  /** The colour of the light it throws on the scene, linear RGB. */
  light: [number, number, number];
  /** The flat background a chroma-keyed style draws it on: of CHROMA, the colour its own are farthest from. */
  chroma: keyof typeof CHROMA;
}

/** The backgrounds a chroma-keyed take is drawn on: as a prompt names them, and their colour. */
export const CHROMA = {
  magenta: { says: "magenta (#FF00FF)", rgb: [1, 0, 1] },
  green: { says: "green (#00FF00)", rgb: [0, 1, 0] },
  blue: { says: "blue (#0000FF)", rgb: [0, 0, 1] },
} as const;

export interface Form {
  id: string;
  /** The catalogue's category (vfx-pack.ts manifest). */
  category: string;
  /** The effect's title after the element's name. */
  title: string;
  /** What happens over the clip, `{matter}` the element's. */
  action: string;
  /** It repeats: the frames kept are the stretch of the clip that best closes on itself. */
  loop: boolean;
  /** Seconds it plays in the engine. */
  seconds: number;
  /** When it lands, as a share of its length (the `impact` event); negative: none. */
  impact: number;
  /** The drawing's height in metres. */
  size: number;
  /** Camera shake at the impact (og.Camera trauma), 0 none. */
  shake: number;
  /** The light it throws on the scene at the impact (og.PointLight's intensity, falling to 0 in a quarter second); 0 none. */
  light: number;
}

export const ELEMENTS: readonly Element[] = [
  { id: "fire", tag: "fire", matter: "fire with a white-yellow core, orange and red flames and a little dark smoke", light: [3, 1.6, 0.5], chroma: "blue" },
  { id: "ice", tag: "ice", matter: "ice in pale blue and white: frost, sharp crystals and cold mist", light: [1.2, 2.2, 3], chroma: "magenta" },
  { id: "lightning", tag: "lightning", matter: "lightning in white and electric yellow-violet: jagged forking bolts and crackling arcs", light: [2.6, 2.4, 3.2], chroma: "green" },
  { id: "poison", tag: "poison", matter: "poison in acid green and sickly yellow: bubbling liquid, droplets and toxic vapour", light: [1.2, 2.6, 0.6], chroma: "blue" },
  { id: "dark", tag: "dark", matter: "shadow in deep violet and black with a pale violet rim: writhing tendrils and smoke", light: [1.6, 0.6, 2.4], chroma: "green" },
  { id: "light", tag: "arcane", matter: "holy light in white and gold: radiant rays, soft halos and drifting motes", light: [3, 2.6, 1.4], chroma: "blue" },
  { id: "water", tag: "water", matter: "water in clear blue and white foam: splashing sheets, droplets and spray", light: [0.8, 1.8, 2.8], chroma: "magenta" },
  { id: "wind", tag: "wind", matter: "wind in pale green-white: curling streaks of air, swirling leaves of light", light: [1.6, 2.4, 2], chroma: "magenta" },
  { id: "earth", tag: "earth", matter: "earth in brown and ochre: cracked rock, flying stones and dust", light: [2.2, 1.6, 0.9], chroma: "blue" },
  { id: "nature", tag: "nature", matter: "nature in leaf green and blossom pink: vines, leaves and petals", light: [1.2, 2.4, 0.9], chroma: "blue" },
  { id: "arcane", tag: "arcane", matter: "arcane energy in violet and cyan: glowing runes, rings and sparkling motes", light: [2, 1.2, 3], chroma: "green" },
];

export const FORMS: readonly Form[] = [
  {
    id: "cast", category: "magic-impact", title: "Cast",
    action: "It starts from nothing: wisps of {matter} are drawn inward from all around and gather into a small bright ball at the centre, which swells, then releases in one sharp flare and vanishes, ending on the empty background.",
    loop: false, seconds: 0.9, impact: 0.72, size: 1.6, shake: 0, light: 3,
  },
  {
    id: "bolt", category: "magic-projectile", title: "Bolt",
    action: "A compact ball of {matter} hangs in the centre as if flying to the right at speed: its head stays in place while a tapering tail streams away to the left, flickering steadily the whole time without growing or fading.",
    loop: true, seconds: 0.6, impact: -1, size: 1.0, shake: 0, light: 0,
  },
  {
    id: "impact", category: "hit-spark", title: "Impact",
    action: "It starts from nothing: a sudden burst of {matter} hits at the centre with a bright flash, throws short streaks and small pieces outward in a star shape, then everything thins and vanishes, ending on the empty background.",
    loop: false, seconds: 0.6, impact: 0.1, size: 1.8, shake: 0.25, light: 4,
  },
  {
    id: "burst", category: "explosion", title: "Burst",
    action: "It starts from nothing: a large explosion of {matter} blooms from the centre, a bright core swelling into a round billowing mass, which then breaks apart, curls and thins away until nothing is left, ending on the empty background.",
    loop: false, seconds: 1.0, impact: 0.08, size: 3.2, shake: 0.5, light: 6,
  },
  {
    id: "slash", category: "slash", title: "Slash",
    action: "It starts from nothing: one fast crescent-shaped cut of {matter} sweeps through the centre from upper left to lower right, hangs for an instant as a bright arc, then breaks into small pieces that vanish, ending on the empty background.",
    loop: false, seconds: 0.45, impact: 0.2, size: 2.0, shake: 0.15, light: 0,
  },
  {
    id: "pillar", category: "magic-impact", title: "Pillar",
    action: "It starts from nothing: a vertical column of {matter} strikes down the middle of the frame from the top to the centre, flares widest where it lands, holds a moment, then narrows and vanishes, ending on the empty background.",
    loop: false, seconds: 0.9, impact: 0.18, size: 3.6, shake: 0.4, light: 4,
  },
  {
    id: "aura", category: "status", title: "Aura",
    action: "A steady upright oval aura of {matter} burns in the centre, its strands rising and curling without pause, neither growing nor fading, around an empty middle.",
    loop: true, seconds: 1.2, impact: -1, size: 2.2, shake: 0, light: 0,
  },
  {
    id: "ring", category: "marker", title: "Ring",
    action: "It starts from nothing: seen from directly above, a thin circle of {matter} draws itself around the centre, fills with turning patterns, pulses once brightly, then fades away, ending on the empty background.",
    loop: false, seconds: 1.4, impact: 0.55, size: 3.0, shake: 0, light: 2,
  },
];
