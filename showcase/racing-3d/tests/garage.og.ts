// The garage, a second scene: preloaded behind a loading stage, put in place
// with the car on its turntable, a pick that retunes the car, and the circuit
// put back on leaving, the garage's preload let go.
import { describe, expect, test } from "bun:test";
import { runPlaytest } from "@origingame/engine/playtest";

interface Drawn {
  entities: { id: string; reason: string }[];
}

const ALWAYS = ["entity:car:og.Transform.position.y>-1", "state:kmh<250"];

describe("the garage", () => {
  test("into the garage, the rally picked, and back to the circuit to drive it", async () => {
    const run = await runPlaytest({
      runs: 2,
      size: "640x360",
      invariants: ALWAYS,
      require: ["the garage is put in place", "a car is picked in the garage", "the circuit comes back from the garage"],
      commands: [
        "0.2:ui:activate:#garage",
        "1.0:expect:state:garage==3",
        "1.0:expect:state:scene==base/scenes/garage",
        "1.0:expect:state:shot==cam/garage",
        "1.0:expect:entity:garage/lamp-key:og.PointLight.intensity>0",
        "1.0:dump_drawn:garage.json",
        "1.0:screenshot:garage.png",
        "1.2:ui:activate:#pick-rally",
        "1.4:expect:state:garageCar==rally",
        "1.4:expect:entity:car/body:og.Transform.position.y<-0.369",
        "1.4:expect:entity:car/body:og.Transform.position.y>-0.371",
        "1.4:dump_ui:selection.json",
        "1.5:ui:activate:#garage-back",
        "2.0:expect:state:garage==0",
        "2.0:expect:state:scene==base/scenes/circuit",
        "2.1:show:playing",
        "2.2:key_down:KeyW",
        // The rally is handed over in first: it drives off on the throttle alone.
        "4.0:expect:state:gear>=1",
        "4.0:expect:state:kmh>10",
        "4.0:dump_drawn:circuit.json",
        "4.1:quit",
      ].join(";"),
    });
    expect(run.hashes[0], "the run replays to the same world").toBe(run.hashes[1]);
    const choices = run.json<{ elements: { id: string; name: string }[] }>("selection.json").elements.filter((e) => e.id.startsWith("pick-"));
    expect(choices).toHaveLength(3);
    expect(choices.find((e) => e.id === "pick-rally")?.name).toBe("Driving the Rally");
    const garage = run.json<Drawn>("garage.json").entities;
    const circuit = run.json<Drawn>("circuit.json").entities;
    for (const id of ["hills", "range"]) {
      expect(garage.find((e) => e.id === id)?.reason, id).toBe("hidden");
      expect(circuit.find((e) => e.id === id)?.reason, id).toBe("drawn");
    }
    run.frame("garage.png", () => {
      // The car on the turntable under the garage's lamps, in the solo shot's view.
      for (const id of ["car/body", "garage/east", "garage/west"]) {
        expect(garage.find((e) => e.id === id)?.reason, id).toBe("drawn");
      }
    });
  });
});
