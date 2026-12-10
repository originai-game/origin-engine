import { bool, defineResource, defineSystem, Entity, og, Texture, u32, type World } from "@origingame/engine";
import { ISLAND_SIZE } from "../lib/grotto.ts";

/** Ticks between two redraws of the chart while it is open. */
const CHART_EVERY = 20;

/** The island chart: a top-down og.CameraView drawn into a render target the HUD shows while it is open. */
export const Chart = defineResource("Chart", { view: Entity(), texture: Texture(), open: bool(false), opened: u32(0) });

function defineChartInputs(world: World): void {
  og.input.defineAction(world, { name: "chart", label: "Chart", actionMap: "gameplay", bindings: [{ control: "KeyM" }] });
}

/** The chart's camera hangs over the island looking straight down; it draws only while the chart is open. */
export function startChart(world: World): void {
  defineChartInputs(world);
  const target = og.render.renderTarget(world, { width: 512, height: 512 });
  if (!target.ok) throw new Error(target.reason);
  const eye = { x: 0, y: 220, z: 0 };
  const view = world.spawn({ name: "chart/view", position: eye, quaternion: og.transform.lookAt(eye, { x: 0, y: 0, z: 0 }, { x: 0, y: 0, z: -1 }) });
  if (!view.ok) return;
  world.insert(view.value, og.CameraView, { target: target.value.target, orthographic: true, height: ISLAND_SIZE, near: 1, far: 400, everyTicks: CHART_EVERY, active: false, exposure: 1.1 });
  const chart = world.resource(Chart);
  if (chart.ok) Object.assign(chart.value, { view: view.value, texture: target.value.texture });
}

/** M opens and closes the chart. */
export const ChartToggle = defineSystem(
  "ChartToggle",
  { writes: [Chart, og.CameraView], state: "session", value: "playing" },
  (_q, _time, world) => {
    const chart = world.resource(Chart);
    if (!chart.ok || !og.input.isActionJustPressed(world, "chart")) return;
    chart.value.open = !chart.value.open;
    if (chart.value.open) chart.value.opened += 1;
    world.set(chart.value.view, og.CameraView, { active: chart.value.open });
    og.assert.reachable("the island chart opens");
  },
);

export function chartFacts(world: World) {
  const chart = world.resource(Chart);
  return { chartOpen: chart.ok && chart.value.open ? 1 : 0 };
}
