import { file } from "@origingame/engine/author";

// The night over the Archive: a painted panorama of stars, the moon and the
// sea of clouds below, drawn as the sky and lighting the scene. The moon is
// extracted as the key light. It streams after play starts (the afterglow
// scene's group) and replaces archive-night-start once it is in place.
export default file.environment({
  source: { equirect: "assets/sky/archive-night.png" },
  size: 256,
});
