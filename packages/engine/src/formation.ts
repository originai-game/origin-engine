import type { og } from "@origingame/engine";

// Hungarian assignment. Column zero starts each augmenting path; stable scans
// break ties in input order. Only the current frontier needs distance storage.
export const formationSlots: typeof og.nav.formationSlots = (members, slots) => {
  const n = members.length;
  if (n !== slots.length) return { ok: false, reason: "Each member needs one formation slot" };
  const owner = new Uint32Array(n + 1);
  const via = new Uint32Array(n + 1);
  const row = new Float64Array(n + 1);
  const col = new Float64Array(n + 1);
  const slack = new Float64Array(n + 1);
  const seen = new Uint8Array(n + 1);
  for (let i = 1; i <= n; i++) {
    owner[0] = i;
    slack.fill(Infinity);
    seen.fill(0);
    let j = 0;
    do {
      seen[j] = 1;
      const a = members[owner[j] - 1];
      let delta = Infinity, next = 0;
      for (let k = 1; k <= n; k++) {
        if (seen[k]) continue;
        const b = slots[k - 1];
        const dx = a.x - b.x, dz = a.z - b.z;
        const cost = Math.sqrt(dx * dx + dz * dz) - row[owner[j]] - col[k];
        if (!Number.isFinite(cost)) return { ok: false, reason: "Formation distances must be finite" };
        if (cost < slack[k]) {
          slack[k] = cost;
          via[k] = j;
        }
        if (slack[k] < delta) {
          delta = slack[k];
          next = k;
        }
      }
      for (let k = 0; k <= n; k++) {
        if (seen[k]) {
          row[owner[k]] += delta;
          col[k] -= delta;
        } else slack[k] -= delta;
      }
      j = next;
    } while (owner[j]);
    do {
      owner[j] = owner[via[j]];
      j = via[j];
    } while (j);
  }
  const value = new Array<number>(n);
  for (let j = 1; j <= n; j++) value[owner[j] - 1] = j - 1;
  return { ok: true, value };
};
