import { t, useStore, useWorld } from "@origingame/engine/ui";
import { RhythmResults } from "@origingame/engine/ui/components";
import { sendShell } from "./shell-state.ts";
import { kitOutcome } from "./kit-outcome.ts";
import { rhythmHud } from "./hud-state.ts";

function RhythmOutcomeRoute(props: { clearedOverride?: boolean }) {
  const world = useWorld();
  const outcome = useStore(kitOutcome(world));
  const hud = useStore(rhythmHud(world));

  const cleared = () => props.clearedOverride ?? outcome().won;
  const counts = () => [
    { id: "perfect", judgement: "perfect", label: t("kit.rhythm.judge.perfect"), count: hud().counts.perfect },
    { id: "great", judgement: "great", label: t("kit.rhythm.judge.great"), count: hud().counts.great },
    { id: "good", judgement: "good", label: t("kit.rhythm.judge.good"), count: hud().counts.good },
    { id: "miss", judgement: "miss", label: t("kit.rhythm.judge.miss"), count: hud().counts.miss },
  ];

  return (
    <RhythmResults
      song={t("kit.rhythm.songTitle")}
      grade={outcome().grade || hud().grade}
      cleared={cleared()}
      score={outcome().score || hud().score}
      previous={hud().previousBest}
      newBest={hud().newBest}
      maxCombo={hud().maxCombo}
      accuracy={hud().accuracyText}
      mark={cleared() ? hud().mark : ""}
      counts={counts()}
      canRetry
      onRetry={() => sendShell(world, "new")}
      onNext={() => sendShell(world, "menu")}
    />
  );
}

export function KitResultsScreen() {
  return <RhythmOutcomeRoute />;
}

export function KitGameOverScreen() {
  return <RhythmOutcomeRoute clearedOverride={false} />;
}
