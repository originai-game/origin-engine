// Two farmers in one room through the real relay: each process holds one
// seat and walks its own farmer from its keys (og.net.submit into its seat's
// og.PlayerInput), and both worlds end on one shared hash (og.net.hash)
// with no desync. Which seat a process holds is the room's to give. Each
// process's own camera (og.Camera, outside the shared hash) is on its own
// farmer; both hear the farm from one shared `ears` between the farmers.
import { expect, test } from "bun:test";
import { runPlaytest } from "@origingame/engine/playtest";
import { budget } from "./budget.ts";

type Dump = { id: unknown; components: { "og.Transform": { position: [number, number, number] }; Farmer: { seat: number; steps: number; away: number }; "og.AudioListener"?: unknown } };
type Camera = { value: { position: [number, number, number] } };
type Lock = { value: { localPlayer: number } };

const START = { x: 23, y: 22.5 };

test("both seats supply inputs: each farmer walks from its own peer's keys, one shared farm", async () => {
  const end = ["3:dump_entity:farmer-0:f0.json", "3:dump_entity:farmer-1:f1.json", "3:dump_entity:ears:ears.json", "3:get:og.Lockstep:lock.json", "3:get:og.Camera:cam.json", "3:expect:state:seated==2", "3:expect:state:running==1", "3:expect:state:finalKnown==1", "3.1:quit"];
  const south = ["0:show:playing", "0.5:key_down:KeyS", "1.6:key_up:KeyS", "1.8:pack", "2.9:expect:state:localSeeds==16", ...end].join(";");
  const east = ["0:show:playing", "0.5:key_down:KeyD", "1.6:key_up:KeyD", "2.9:expect:state:localSeeds==10", ...end].join(";");
  const run = await runPlaytest({
    size: "960x540",
    commands: south,
    platform: { products: [{ id: "seed-pack", title: "Seed pack" }], outcomes: { "purchase.buy": ["pending"] } },
    room: { players: 2, name: "farm", commands: [south, east] },
    invariants: ["state:seated>=1"],
    require: ["both seats supply inputs", "a second farmer joins", "a farmer steps"],
    budget: budget("lights-2d"),
  });
  expect(run.peers, "one peer beside the run").toHaveLength(1);
  const peer = run.peers[0]!;
  expect(peer.tick, "both quit on the shared tick").toBe(run.tick);
  expect(run.lockstep?.running === true && peer.lockstep?.running === true, "both worlds ran lockstep").toBe(true);
  expect([run.lockstep?.peer, peer.lockstep?.peer].sort(), "each seat has one peer").toEqual([0, 1]);
  expect([run.lockstep?.desync, peer.lockstep?.desync], "no tick desynchronized").toEqual([null, null]);
  expect(run.netHash.length, "the run has a shared hash").toBeGreaterThan(0);
  expect(peer.netHash, "both worlds end with the same hash").toBe(run.netHash);
  for (const f of ["f0.json", "f1.json"]) expect(peer.json<Dump>(f).components.Farmer, `${f}: both peers hold the same farmer`).toStrictEqual(run.json<Dump>(f).components.Farmer);
  // The run walked its seat's farmer south, the peer its seat's east.
  const southSeat = run.json<Lock>("lock.json").value.localPlayer;
  const eastSeat = peer.json<Lock>("lock.json").value.localPlayer;
  expect(southSeat + eastSeat, "the two processes hold the two seats").toBe(1);
  const south1 = run.json<Dump>(`f${southSeat}.json`).components["og.Transform"].position;
  const east1 = run.json<Dump>(`f${eastSeat}.json`).components["og.Transform"].position;
  expect(START.y - south1[1], "the run's farmer walked south").toBeGreaterThan(2);
  expect(east1[0] - START.x, "the peer's farmer walked east").toBeGreaterThan(2);
  // Each process looks at its own farmer.
  for (const [who, seat, at] of [[run, southSeat, south1], [peer, eastSeat, east1]] as const) {
    const cam = who.json<Camera>("cam.json").value.position;
    expect(Math.abs(cam[0] - at[0]) + Math.abs(cam[1] - at[1]), `seat ${seat}'s camera is on its own farmer`).toBeLessThan(0.5);
  }
  // Both hear from the same ears, midway between the farmers; no farmer listens.
  const ears = run.json<Dump>("ears.json");
  expect(ears.components["og.AudioListener"] !== undefined, "the ears listen").toBe(true);
  expect(peer.json<Dump>("ears.json"), "both peers hear from the same entity, in the same place").toStrictEqual(ears);
  const mid = ears.components["og.Transform"].position;
  expect(Math.abs(mid[0] - (south1[0] + east1[0]) / 2) + Math.abs(mid[1] - (south1[1] + east1[1]) / 2), "the ears are between the farmers").toBeLessThan(0.01);
  for (const f of ["f0.json", "f1.json"]) for (const who of [run, peer]) expect(who.json<Dump>(f).components["og.AudioListener"], `${f}: no farmer listens`).toBeUndefined();
});

test("in rollback a seat whose player leaves is dropped, its farmer dozes, and it takes the seat again on rejoining", async () => {
  // The first peer to the room is its authority and stays; the other leaves and comes back.
  const stay = ["0:rollback:8", "0:show:playing", "0.5:key_down:KeyS", "1.2:key_up:KeyS", "6:expect:state:drops==1", "6:expect:state:rejoins==1", "6:expect:state:rollback==1", "6:expect:state:seated==2", "6.1:quit"].join(";");
  const roam = ["0:rollback:8", "0:show:playing", "0.5:key_down:KeyD", "1.2:key_up:KeyD", "2:leave", "3:rejoin:farm", "6:expect:state:drops==1", "6:expect:state:rejoins==1", "6:expect:state:seated==2", "6.1:quit"].join(";");
  const run = await runPlaytest({
    commands: stay,
    room: { players: 2, name: "farm", commands: [stay, roam] },
    invariants: ["state:seated>=1", "state:drops<=1"],
    require: ["a dropped seat's farmer dozes", "a seat is taken again", "a second farmer joins"],
    budget: budget("lights-2d"),
  });
  const peer = run.peers[0]!;
  expect([run.lockstep?.desync, peer.lockstep?.desync], "no tick desynchronized").toEqual([null, null]);
  expect(peer.netHash, "after the rejoin both worlds end with the same hash").toBe(run.netHash);
});
