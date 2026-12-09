import { file, ref } from "@origingame/engine/author";

// The archive's shelves, each naming the evidence filed from it; evidence names them back by `traces`.
export default file.table({
  record: "Archive",
  rows: [
    { id: "vault", values: { shelf: 5, name: { text: { key: "study.archive.vault", base: "The Lower Vault" } }, holds: { table: ref("base/tables/evidence"), row: "ledger" } } },
    { id: "scriptorium", values: { shelf: 2, name: { text: { key: "study.archive.scriptorium", base: "The Scriptorium" } }, holds: { table: ref("base/tables/evidence"), row: "key" } } },
  ],
});
