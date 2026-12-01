import { useStore, useWorld, t } from "@origingame/engine/ui";
import { ResultsScreen } from "@origingame/engine/ui/screens/results.tsx";
import { GameOverScreen } from "@origingame/engine/ui/screens/game-over.tsx";
import { sendShell } from "./shell-state.ts";
import { kitOutcome } from "./kit-outcome.ts";
import { sendIdleUi } from "./hud-state.ts";

function resolveCopy(keyOrText: string, fallbackKey: string): string {
  if (!keyOrText) return t(fallbackKey);
  const localized = t(keyOrText);
  return localized !== keyOrText ? localized : keyOrText;
}

export function KitResultsScreen() {
  const world = useWorld();
  const outcome = useStore(kitOutcome(world));
  return (
    <ResultsScreen
      won={outcome().won}
      grade={outcome().grade}
      title={resolveCopy(outcome().title, "kit.outcome.victory")}
      stats={outcome().stats.map((row) => ({
        ...row,
        name: resolveCopy(row.name, row.name),
      }))}
      rewards={[]}
      tab="summary"
      onAgain={() => sendShell(world, "new")}
      onContinue={() => {
        sendIdleUi(world, "keep-playing");
        sendShell(world, "resume");
      }}
    />
  );
}

export function KitGameOverScreen() {
  const world = useWorld();
  const outcome = useStore(kitOutcome(world));
  return (
    <GameOverScreen
      title={resolveCopy(outcome().title, "kit.outcome.defeat")}
      score={outcome().score}
      best={outcome().best}
      price=""
      left={0}
      onRetry={() => sendShell(world, "new")}
      onQuit={() => sendShell(world, "menu")}
    />
  );
}
