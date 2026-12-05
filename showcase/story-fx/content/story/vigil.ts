import { file, ref } from "@origingame/engine/author";

// The vigil at the dais: Orin tells Mira the Ember Codex is guttering, and she
// picks the rite that rekindles it. The Rite of Frost is open only once she
// has asked what the Codex is. The chosen rite is emitted as `rite`, which
// the game takes as the flow's outcome. Lines are i18n keys
// (content/strings/story.*.ts).
const v = (name: string) => ({ kind: "variable", name }) as const;
const lit = (value: string | boolean) => ({ kind: "literal", value }) as const;
const line = (id: string, speaker: string) => ({ kind: "line", id, speaker, text: { key: `vigil.${id}` } }) as const;

export default file.dialogue({
  name: "vigil",
  start: "start",
  vars: [
    { name: "insight", value: false, global: true },
    { name: "rite", value: "", global: true },
  ],
  speakers: [
    { id: "mira", name: "speaker.mira", portrait: ref("base/portraits/mira"), side: "left" },
    { id: "orin", name: "speaker.orin", portrait: ref("base/portraits/orin"), side: "right" },
  ],
  nodes: [
    {
      id: "start",
      steps: [
        { kind: "quest", operation: { kind: "start", quest: "rekindle" } } as const,
        line("orin.came", "orin"),
        line("mira.felt", "mira"),
        line("orin.spells", "orin"),
        line("mira.how", "mira"),
        line("orin.rites", "orin"),
        { kind: "quest", operation: { kind: "stage", quest: "rekindle", stage: "choose" } } as const,
        { kind: "goto", node: "rites" } as const,
      ],
    },
    {
      id: "rites",
      choices: [
        { id: "ask", kind: "ask", text: { key: "vigil.choice.ask" }, condition: { kind: "not", value: v("insight") }, goto: "lore" },
        { id: "flame", kind: "fire", text: { key: "vigil.choice.flame" }, goto: "flame" },
        { id: "storm", kind: "storm", text: { key: "vigil.choice.storm" }, goto: "storm" },
        { id: "frost", kind: "frost", text: { key: "vigil.choice.frost" }, condition: v("insight"), reason: { key: "vigil.choice.frost.reason" }, goto: "frost" },
      ],
    },
    {
      id: "lore",
      steps: [
        line("orin.lore1", "orin"),
        line("orin.lore2", "orin"),
        line("mira.understand", "mira"),
        { kind: "set", name: "insight", value: lit(true) } as const,
        { kind: "goto", node: "rites" } as const,
      ],
    },
    ...["flame", "storm", "frost"].map((rite) => ({
      id: rite,
      steps: [
        line(`mira.${rite}`, "mira"),
        line(`orin.${rite}`, "orin"),
        { kind: "set", name: "rite", value: lit(rite) } as const,
        { kind: "quest", operation: { kind: "stage", quest: "rekindle", stage: "rite" } } as const,
        { kind: "emit", name: "rite", value: lit(rite) } as const,
        { kind: "end" } as const,
      ],
    })),
  ],
});
