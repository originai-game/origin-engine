import { file, ref } from "@origingame/engine/author";

// Solen's testimony after the verdict, and the barks Solen mutters from behind the vault curtain.
export default file.dialogue({
  name: "solen",
  start: "testimony_trusted",
  speakers: [
    { id: "solen", name: "story.speaker.solen", portrait: ref("base/ui/solen-portrait"), side: "left", expression: "calm" },
    { id: "narrator", name: "story.speaker.narrator", portrait: ref("base/ui/item-margin-ink"), side: "right" },
  ],
  nodes: [
    {
      id: "testimony_trusted",
      steps: [
        { kind: "line", id: "testimony.trusted.1", speaker: "solen", expression: "relieved", shot: "shot-solen", voice: ref("base/audio/solen-voice"), text: { key: "testimony.trusted.1", args: { name: { kind: "variable", name: "inspector" } } } },
        { kind: "line", id: "testimony.trusted.2", speaker: "solen", expression: "calm", shot: "shot-codex", voice: ref("base/audio/solen-voice"), text: { key: "testimony.trusted.2", args: { clues: { kind: "variable", name: "clues" } } } },
        { kind: "emit", name: "verdict", value: { kind: "literal", value: "trusted" } },
      ],
    },
    {
      id: "testimony_guarded",
      steps: [
        { kind: "line", id: "testimony.guarded.1", speaker: "solen", expression: "stern", shot: "shot-solen", voice: ref("base/audio/solen-voice"), text: { key: "testimony.guarded.1", args: { name: { kind: "variable", name: "inspector" } } } },
        { kind: "line", id: "testimony.guarded.2", speaker: "narrator", shot: "shot-codex", text: { key: "testimony.guarded.2", args: { clues: { kind: "variable", name: "clues" } } } },
        { kind: "emit", name: "verdict", value: { kind: "literal", value: "guarded" } },
      ],
    },
  ],
  vars: [
    { name: "clues", value: 0, global: true },
    { name: "inspector", value: "Vale", global: true },
  ],
  barks: [
    { id: "idle_dust", topic: "idle", speaker: "solen", cooldown: 240, duration: 150, lines: [{ id: "bark.idle.dust", text: { key: "bark.idle.dust" } }] },
    { id: "idle_lamp", topic: "idle", speaker: "solen", cooldown: 240, duration: 150, lines: [{ id: "bark.idle.lamp", text: { key: "bark.idle.lamp" } }] },
    {
      id: "evidence_noted",
      topic: "evidence",
      speaker: "solen",
      priority: 2,
      duration: 150,
      when: { kind: "binary", op: "ge", left: { kind: "variable", name: "clues" }, right: { kind: "literal", value: 1 } },
      lines: [{ id: "bark.evidence", text: { key: "bark.evidence", args: { clues: { kind: "variable", name: "clues" } } } }],
    },
  ],
});
