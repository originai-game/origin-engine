import { file, ref } from "@origingame/engine/author";

// Everything the folio can hold: clues found, artifacts carried, notes on the case.
export default file.table({
  record: "Evidence",
  rows: [
    { id: "ledger", values: { kind: "clue", bit: 1, bearing: 12, traces: [{ table: ref("base/tables/archives"), row: "vault" }, { table: ref("base/tables/archives"), row: "scriptorium" }], title: "study.clue.ledger.title", body: "study.clue.ledger.body", icon: { asset: ref("base/ui/item-margin-ink") } } },
    { id: "seal", values: { kind: "clue", bit: 2, title: "study.clue.seal.title", body: "study.clue.seal.body", icon: { asset: ref("base/ui/item-wax-seal") } } },
    { id: "cipher", values: { kind: "clue", bit: 4, title: "study.clue.cipher.title", body: "study.clue.cipher.body", icon: { asset: ref("base/ui/item-cipher-lens") } } },
    { id: "oath", values: { kind: "clue", bit: 8, title: "study.clue.oath.title", body: "study.clue.oath.body", icon: { asset: ref("base/ui/item-wax-seal") } } },
    { id: "wax", values: { kind: "artifact", bit: 1, carried: 1, title: "study.artifact.wax.title", body: "study.artifact.wax.body", icon: { asset: ref("base/ui/item-wax-seal") } } },
    { id: "key", values: { kind: "artifact", bit: 2, bearing: 7, opens: { row: "sanctum" }, traces: [{ table: ref("base/tables/archives"), row: "scriptorium" }], title: "study.artifact.key.title", body: "study.artifact.key.body", icon: { asset: ref("base/ui/item-brass-key") } } },
    { id: "ribbon", values: { kind: "artifact", bit: 4, title: "study.artifact.ribbon.title", body: "study.artifact.ribbon.body", icon: { asset: ref("base/ui/item-cipher-lens") } } },
    { id: "solen", values: { kind: "note", bit: 1, carried: 1, title: "study.note.solen.title", body: "study.note.solen.body", icon: { asset: ref("base/ui/solen-portrait") } } },
    { id: "verdict", values: { kind: "note", bit: 2, carried: 1, title: "study.note.verdict.title", body: "study.note.verdict.body", icon: { asset: ref("base/ui/item-margin-ink") } } },
    { id: "sanctum", values: { kind: "note", bit: 4, bearing: 3, title: "study.note.sanctum.title", body: "study.note.sanctum.body", icon: { asset: ref("base/ui/item-brass-key") } } },
  ],
});
