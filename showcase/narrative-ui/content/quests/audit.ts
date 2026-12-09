import { file } from "@origingame/engine/author";

const event = (name: string) => ({
  kind: "binary" as const,
  op: "eq" as const,
  left: { kind: "variable" as const, name: "event.name" },
  right: { kind: "literal" as const, value: name },
});

// The midnight audit: gather the evidence, then hear Solen's account.
export default file.quest({
  id: "audit",
  title: "quest.audit",
  category: "main",
  giver: "story.speaker.solen",
  region: "study.note.sanctum.title",
  summary: "quest.audit.summary",
  stages: [
    {
      id: "gather",
      objectives: [{ id: "evidence", text: { key: "quest.audit.evidence" }, target: 3, on: "og.StoryEvent", filter: event("evidence") }],
      next: "testimony",
    },
    {
      id: "testimony",
      summary: "quest.audit.testimony.summary",
      objectives: [{ id: "verdict", text: { key: "quest.audit.verdict" }, on: "og.StoryEvent", filter: event("verdict") }],
    },
  ],
});
