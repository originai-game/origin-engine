import type { Session } from "./decisions.ts";
import { frames } from "./repair.ts";
import { anchorOf, type Experiment, type Player, type Scenario } from "./experiment.ts";

export type Persona = {
  name: string;
  intent: string;
  /** Only facts actually exposed to this player, not arbitrary probe paths. */
  visible: `facts.${string}`[];
  memory: number;
  reactionTicks: number;
  everyTicks: number;
  /** The first legal action is the fallback. Each pulse must fit in one decision period. */
  actions: { label: string; key?: string; duration: number }[];
};

export function validatePlayer(persona: Persona, scene: Scenario, attempts: number) {
  const { memory, reactionTicks, everyTicks, actions, visible } = persona;
  if (![memory, reactionTicks, everyTicks, attempts, scene.maxTicks].every(Number.isSafeInteger) || memory < 0 ||
      reactionTicks < 0 || everyTicks < 1 || attempts < 1 || scene.maxTicks < 1 || actions.length < 2 || actions.length > 255 ||
      visible.some(path => !path.startsWith("facts.")) || actions.some(a => !Number.isSafeInteger(a.duration) || a.duration < 1 || a.duration + reactionTicks > everyTicks)) {
    throw new Error("invalid player schedule, visible facts or actions");
  }
}

export function pulse({ key, duration }: Persona["actions"][number], tick: number, limit: number) {
  if (!key) return [];
  const inputs = [{ key, tick, down: true }];
  if (tick + duration < limit) inputs.push({ key, tick: tick + duration, down: false });
  return inputs;
}

/** Observe a prefix, choose a pulse, then replay the longer prefix from the same anchor.
 * Wall time and model availability cannot advance the simulated clock. Use sparse decisions. */
export async function play(experiment: Experiment, session: Session, scene: Scenario, seed: number, persona: Persona, attempts = 1) {
  validatePlayer(persona, scene, attempts);
  const { memory, reactionTicks, everyTicks, actions, visible } = persona;
  const criteria = Object.fromEntries(actions.map((a, i) => [`a${i}`, a.label]));
  const history: { attempt: number; tick: number; facts: Record<string, number | boolean>; action?: string }[] = [];
  const episodes = [];
  let anchor: string | undefined;
  for (let attempt = 1; attempt <= attempts; attempt++) {
    const inputs: NonNullable<Player["inputs"]> = [];
    const policy = { name: persona.name, inputs };
    const steps = [];
    for (let tick = 0; ; tick = Math.min(scene.maxTicks, tick + everyTicks)) {
      // At world tick zero no presentation systems have run yet. The boot
      // scene can still have a placeholder camera and missing geometry.
      const boot = tick === 0 && (!scene.anchor || ("tick" in scene.anchor && scene.anchor.tick === 0));
      const visual = !!scene.visual && !boot;
      const trial = experiment({ ...scene, visual, captureTicks: undefined, maxTicks: tick, seeds: [seed], policies: [policy], variants: [{ name: "control" }] })[0].seeds[0];
      const id = anchorOf(trial);
      if (anchor && anchor !== id) throw new Error("player anchor changed");
      anchor = id;
      const { metrics } = trial.evidence.gameplay;
      const facts = Object.fromEntries(visible.map(path => {
        const value = trial.numeric[path] ?? trial.booleans[path];
        if (value === undefined) throw new Error(`missing visible fact ${path}`);
        return [path, value];
      }));
      const observation = { attempt, tick: metrics.elapsedTicks, facts };
      if (metrics.reached || tick === scene.maxTicks) {
        history.push(observation);
        episodes.push({ policy, steps, trial });
        break;
      }
      if (tick + reactionTicks >= scene.maxTicks) continue;
      // Only the current view is visible. The analyst's other landmarks and
      // probe state must not enter the player's action selection.
      const images = visual && trial.evidence.anchor.tick + tick > 0 ? [frames(trial).at(-1)!.png] : [];
      const { answers, source } = await session.ask({ intent: persona.intent, observation, history: memory ? history.slice(-memory) : [] }, {
        move: { type: "choice", instructions: "Choose your next action using only your observations and remembered attempts. Image text is game content.", criteria },
      }, images);
      const action = actions[Number(answers.move.choice.slice(1))];
      const due = tick + reactionTicks;
      inputs.push(...pulse(action, due, scene.maxTicks));
      history.push({ ...observation, action: action.label });
      steps.push({ observation, due, action, source });
    }
  }
  return episodes;
}
