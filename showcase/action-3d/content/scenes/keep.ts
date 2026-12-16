import { file, ref } from "@origingame/engine/author";

// The keep's courtyard streams in one pack behind the title screen: the
// characters, their arms, the props, the stone, the sounds and the effects'
// maps. The boot holds the engine, the shell and the look; the loading screen
// waits on this group.
export default file.scene({
  streams: {
    courtyard: {
      priority: 10,
      assets: [
        ref("base/models/knight"),
        ref("base/models/revenant"),
        ref("base/models/sword"),
        ref("base/models/axe"),
        ref("base/models/brazier"),
        ref("base/models/column"),
        ref("base/models/barrel"),
        ref("base/models/crate"),
        ref("base/models/lantern"),
        ref("base/models/gothic-arch"),
        ref("base/models/keep-spire"),
        ref("base/models/rubble"),
        ref("base/models/war-banner"),
        ref("base/textures/spark"),
        ref("base/fx/parry"),
        ref("base/textures/flagstone-diff"),
        ref("base/textures/flagstone-arm"),
        ref("base/textures/flagstone-nor"),
        ref("base/textures/stone-brick-diff"),
        ref("base/textures/stone-brick-arm"),
        ref("base/textures/stone-brick-nor"),
        ref("base/sounds/body-fall"),
        ref("base/sounds/crate-break"),
        ref("base/sounds/fire-loop"),
        ref("base/sounds/footstep"),
        ref("base/sounds/hit-armor"),
        ref("base/sounds/hit-flesh"),
        ref("base/sounds/hit-heavy"),
        ref("base/sounds/music-combat"),
        ref("base/sounds/player-hurt"),
        ref("base/sounds/revenant-death"),
        ref("base/sounds/revenant-growl"),
        ref("base/sounds/revenant-scream"),
        ref("base/sounds/roll"),
        ref("base/sounds/swing-heavy"),
        ref("base/sounds/swing-light"),
        ref("base/sounds/wind-loop"),
        ref("base/vfx/cinematic-realism/textures/dent"),
        ref("base/vfx/cinematic-realism/textures/dent-normal"),
        ref("base/vfx/cinematic-realism/textures/dust"),
        ref("base/vfx/cinematic-realism/textures/flames"),
        ref("base/vfx/cinematic-realism/textures/gouge"),
        ref("base/vfx/cinematic-realism/textures/gouge-normal"),
        ref("base/vfx/cinematic-realism/textures/taper"),
      ],
    },
  },
});
