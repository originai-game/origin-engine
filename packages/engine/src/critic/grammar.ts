type Amount = { resource: string; amount: number };
type Trigger = { kind: "streak" | "bank"; count: number };
type Resources = Record<string, { initial: number; min: number; max: number }>;

/** Ordered vocabularies, not prewritten mechanics. Resource names are numeric
 * trial reads. Quantities and decision periods are integral. */
export type Grammar = {
  actions: string[];
  resources: Resources;
  triggers: Trigger[];
  costs: Amount[];
  cooldowns: number[];
  rewards: Amount[];
  events: string[];
  maxSteps?: number;
  maxCandidates?: number;
};

export type MechanicRule = {
  setup: string;
  finish: string;
  trigger: Trigger;
  cost: Amount;
  cooldown: number;
  reward: Amount;
  event: string;
};

type Mechanic = { resources: Resources; rule: MechanicRule };
export type MechanicCandidate = Mechanic & {
  witness: string[];
  predicted: ReturnType<typeof replayMechanic>;
};

function name(value: string) {
  return typeof value === "string" && value.length <= 256 && !!value.trim();
}

function integer(value: number, min: number, max = Number.MAX_SAFE_INTEGER) {
  return Number.isSafeInteger(value) && value >= min && value <= max;
}

function initialState(resources: Resources) {
  const entries = Object.entries(resources);
  if (!entries.length || entries.length > 32) throw new Error("invalid resource count");
  return Object.fromEntries(entries.map(([key, { min, initial, max }]) => {
    if (!name(key) || ![min, initial, max, max - min].every(Number.isSafeInteger) || min > initial || initial > max) {
      throw new Error(`invalid resource limits: ${key}`);
    }
    return [key, initial];
  }));
}

function validTrigger({ kind, count }: Trigger) {
  return (kind === "streak" || kind === "bank") && integer(count, 1);
}

function validAmount(resources: Resources, { resource, amount }: Amount) {
  return name(resource) && Object.hasOwn(resources, resource) && integer(amount, 0);
}

/** One input per decision period; null or an unrelated action interrupts a
 * streak. Each setup pays immediately, with no refunds. Only a full charge
 * can finish, and only if the entire reward fits. Events use zero-based steps. */
export function replayMechanic({ resources, rule }: Mechanic, actions: readonly (string | null)[]) {
  const initial = initialState(resources);
  const state = { ...initial };
  const { setup, finish, trigger, cost, cooldown, reward, event } = rule;
  if (!name(setup) || !name(finish) || setup === finish || !name(event) || !validTrigger(trigger) ||
      !integer(cooldown, 0) || !validAmount(resources, cost) || !validAmount(resources, reward) ||
      !cost.amount || !reward.amount || cost.resource === reward.resource || actions.length > 1024) {
    throw new Error("invalid mechanic or replay length");
  }
  const events: { step: number; event: string }[] = [];
  let charge = 0, remaining = 0;
  for (const [step, action] of actions.entries()) {
    if (remaining) {
      remaining--;
    } else if (action === setup && charge < trigger.count && state[cost.resource] - resources[cost.resource].min >= cost.amount) {
      state[cost.resource] -= cost.amount;
      charge++;
    } else if (action === finish && charge === trigger.count && resources[reward.resource].max - state[reward.resource] >= reward.amount) {
      state[reward.resource] += reward.amount;
      events.push({ step, event });
      charge = 0;
      remaining = cooldown;
    } else if (trigger.kind === "streak") {
      charge = 0;
    }
  }
  const delta = Object.fromEntries(Object.keys(initial).map(key => [key, state[key] - initial[key]]));
  return { resources: state, delta, events, charge, remaining };
}

/** Only setup can build charge and no action replenishes its cost. Thus the
 * shortest possible witness is complete for first-payout reachability. Bound
 * the product even when no combination can pay out. */
export function composeMechanics(config: Grammar): MechanicCandidate[] {
  const { actions, resources, triggers, costs, cooldowns, rewards, events, maxSteps = 32, maxCandidates = 64 } = config;
  initialState(resources);
  const lists = [actions, triggers, costs, cooldowns, rewards, events];
  if (!integer(maxSteps, 2, 64) || !integer(maxCandidates, 1, 256) || actions.length < 2 ||
      lists.some(list => !Array.isArray(list) || !list.length) ||
      lists.reduce((n, list) => n * list.length, actions.length - 1) > 16384 ||
      !actions.every(name) || new Set(actions).size !== actions.length || !events.every(name) ||
      !triggers.every(validTrigger) || !cooldowns.every(n => integer(n, 0)) ||
      ![...costs, ...rewards].every(a => validAmount(resources, a))) throw new Error("invalid or oversized mechanic grammar");

  const candidates: MechanicCandidate[] = [];
  const seen = new Set<string>();
  for (const { kind, count } of triggers) for (const cost of costs) for (const reward of rewards) {
    if (count >= maxSteps || !cost.amount || !reward.amount || cost.resource === reward.resource) continue;
    for (const cooldown of cooldowns) for (const event of events) for (const setup of actions) for (const finish of actions) {
      if (setup === finish) continue;
      const rule = { setup, finish, trigger: { kind, count }, cost: { resource: cost.resource, amount: cost.amount },
        cooldown, reward: { resource: reward.resource, amount: reward.amount }, event };
      const key = JSON.stringify(rule);
      if (seen.has(key)) continue;
      seen.add(key);
      const witness = [...Array<string>(count).fill(setup), finish];
      const predicted = replayMechanic({ resources, rule }, witness);
      if (predicted.events.length === 1 && predicted.delta[cost.resource] < 0 && predicted.delta[reward.resource] > 0) {
        candidates.push({ resources: structuredClone(resources), rule, witness, predicted });
        if (candidates.length === maxCandidates) return candidates;
      }
    }
  }
  return candidates;
}
