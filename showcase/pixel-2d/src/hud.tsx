import { og } from "@origingame/engine";
import { Image, Show, Text, View, t, useRead, useRecord, useResource, useViewport } from "@origingame/engine/ui";
import { BossBar, Hud, IconMeter, InputGlyph, Opening, Plate, Progress, type ScreenStack } from "@origingame/engine/ui/controls";
import { Guardian, STATE } from "./arena.ts";
import { Embers } from "./pickups.ts";
import { pixel } from "./skin.ts";

/**
 * The runner's HUD: its lantern with the portrait, its hearts (its og.Health)
 * and dash charge (its dash og.Ability), the embers gathered, the guardian,
 * the use prompt while it focuses the lever, and the touch stick and buttons.
 */
export function PlatformerHud(props: { stack: ScreenStack<string> }) {
  const health = useRecord("hero", og.Health);
  const dash = useRecord("0/dash", og.Ability);
  const focus = useRecord("hero", og.Interactor);
  const guardian = useResource(Guardian);
  const boss = useRecord("guardian", og.Health);
  const embers = useResource(Embers);
  const touch = useRead((world) => og.input.device(world) === "touch");
  const viewport = useViewport();
  const px = () => pixel(viewport());
  const narrow = () => viewport().width < 580;
  const dashReady = () => (dash()?.charges ?? 1) > 0;
  const charge = () => dashReady() ? 1 : (dash()?.rechargedTicks ?? 0) / Math.max(1, dash()?.rechargeTicks ?? 1);
  const thumb = (action: string, label: string, picture: string) => ({ action, label, icon: `base/ui/skin/${picture}`, only: "touch" as const });

  return (
    <Hud stack={props.stack} class="pixelated" pause={t("shell.pause")} move="move" thumb={{ size: 34 * px() }}
      // The lever comes last, so the three moves keep their places when it is in reach.
      actions={() => [
        thumb("jump", t("cavern.hint.jump"), "act-jump"),
        thumb("attack", t("cavern.hint.attack"), "act-slash"),
        thumb("dash", t("cavern.hint.dash"), "act-dash"),
        ...((focus()?.focus ?? 0) !== 0 ? [{ ...thumb("use", t("cavern.hint.lever"), "act-use"), button: "lever" }] : []),
      ]}
      topStart={() => (
        <Plate part="vitals" width={120 * px()}>
          <Opening name="portrait"><Image hidden src="base/ui/skin/portrait" class="size-full object-cover" /></Opening>
          <Opening name="hearts" class="place-items-center">
            <IconMeter icon="base/ui/skin/heart" size={11 * px()} label={t("cavern.health")} value={health()?.value ?? 0} max={health()?.max ?? 0} />
          </Opening>
          <Opening name="dash">
            <Progress label={dashReady() ? t("cavern.dash.ready") : t("cavern.dash.cooling")} segments={8} value={charge()} max={1} part={dashReady() ? "dash" : "dash-spent"} />
          </Opening>
        </Plate>
      )}
      topEnd={() => (
        <Plate part="embers" width={64 * px()} cue="pop" cueKey={embers()?.taken ?? 0} label={t("cavern.shards")}>
          <Opening name="shard" class="place-items-center"><Image hidden src="base/ui/icon-shard" class="size-full object-contain" /></Opening>
          <Opening name="count" class="place-items-center">
            <Text part="ember-count">{`${embers()?.taken ?? 0}/${embers()?.total ?? 0}`}</Text>
          </Opening>
        </Plate>
      )}
      top={() => (
        <Show when={guardian()?.state === STATE.idle || guardian()?.state === STATE.slam}>
          <BossBar
            part="guardian"
            width={156 * px()}
            name={t("cavern.guardian")}
            phase={guardian()?.state === STATE.slam ? t("cavern.slam") : t("cavern.idle")}
            value={boss()?.value ?? 0}
            max={boss()?.max}
            segments={boss()?.max}
            trail
            healthPart="lava"
          />
        </Show>
      )}
      bottom={() => (
        <Show when={!touch() && (focus()?.focus ?? 0) !== 0}>
          <View part="sign" class="mb-12 flex-row items-center">
            <InputGlyph action="use" size="sm" part="cap" />
            <Text part="sign-word">{t("cavern.hint.lever")}</Text>
          </View>
        </Show>
      )}
    />
  );
}
