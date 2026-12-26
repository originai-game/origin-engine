// What the game may ask of its own server: one question to one character.
import { action, defineContract, s } from "@origingame/engine/schema";

export default defineContract({
  actions: {
    "mind.complete": action({
      input: { entity: s.f64(), prompt: s.str({ max: 120 }), context: s.str({ max: 16384 }), extra: s.str({ max: 600 }) },
      output: {
        text: s.str({ max: 600 }),
        actions: s.array(s.object({ action: s.str({ max: 16 }), payload: s.object({ fact: s.str({ max: 32 }) }) })),
      },
    }),
  },
});
